//! One reader for a seed in the forms that `--from` takes: `phrase=`,
//! `entropy=`, `ms1=` and `seedqr=` hold the same BIP-39 seed, so every verb
//! that starts from a phrase takes all four (`seed-xor split`, `seedqr encode`,
//! `ms-shares split`, `slip39 split`, `derive-child`).
//!
//! The channel is judged on the value as typed: `-` is stdin and `@env:VAR` the
//! variable; a variable whose value is `-` is that text.

use crate::cmd::convert::{FromInput, NodeType};
use crate::error::ToolkitError;
use crate::language::CliLanguage;
use bip39::Mnemonic;
use std::io::{Read, Write};
use zeroize::Zeroizing;

/// The `value_name` of a `--from` that takes a seed in any form.
pub(crate) const VALUE_NAME: &str = "phrase|entropy|ms1|seedqr=<value-or-->";

/// A seed as its words and the language they are in.
pub(crate) struct Seed {
    pub(crate) phrase: Zeroizing<String>,
    pub(crate) language: CliLanguage,
    /// Whether the value itself says the language: typed words, a SeedQR, an
    /// ms1 card that carries one. Bare entropy does not, as hex or on a card.
    pub(crate) names_language: bool,
}

pub(crate) fn holds_seed(node: NodeType) -> bool {
    matches!(
        node,
        NodeType::Phrase | NodeType::Entropy | NodeType::Ms1 | NodeType::Seedqr
    )
}

/// Refuse a `--from` that holds no seed.
pub(crate) fn require_seed(node: NodeType, verb: &str) -> Result<(), ToolkitError> {
    if holds_seed(node) {
        return Ok(());
    }
    Err(ToolkitError::Usage(format!(
        "{verb}: --from only accepts phrase=, entropy=, ms1= or seedqr= (`-` reads the value from \
         stdin, `@env:VAR` from a variable); got {}=",
        node.as_str()
    )))
}

/// The value of a `--from`, `-` and `@env:VAR` resolved; for a value that
/// stands on the command line, the warning.
pub(crate) fn read<R: Read, E: Write>(
    from: &FromInput,
    stdin: &mut R,
    stderr: &mut E,
) -> Result<Zeroizing<String>, ToolkitError> {
    if from.value == "-" {
        return crate::passphrase_input::read_seed_input(stdin);
    }
    let flag = format!("--from {}=", from.node.as_str());
    read_flag(&from.value, &flag, &format!("{flag}-"), stderr)
}

/// A secret given to `flag`: the variable of `@env:VAR`, or the value itself
/// with the warning that names `instead` as the private channel.
pub(crate) fn read_flag<E: Write>(
    value: &str,
    flag: &str,
    instead: &str,
    stderr: &mut E,
) -> Result<Zeroizing<String>, ToolkitError> {
    if !crate::env_sentinel::is_private_ref(value) {
        crate::secret_advisory::secret_in_argv_warning(stderr, flag, instead);
    }
    crate::env_sentinel::resolve_env_var_sentinel(value, flag).map(Zeroizing::new)
}

/// The words of the seed in `value`. `language` is the typed `--language`, or
/// `None`. An ms1 card that carries a language decides it, and a typed one that
/// differs is refused; a SeedQR is always English.
pub(crate) fn seed(
    node: NodeType,
    value: &str,
    language: Option<CliLanguage>,
) -> Result<Seed, ToolkitError> {
    let words = |entropy: &[u8], language: CliLanguage, names_language: bool| {
        let mnemonic =
            Mnemonic::from_entropy_in(language.into(), entropy).map_err(ToolkitError::Bip39)?;
        Ok(Seed {
            phrase: Zeroizing::new(mnemonic.to_string()),
            language,
            names_language,
        })
    };
    let typed = language.unwrap_or_default();
    match node {
        NodeType::Phrase => Ok(Seed {
            phrase: Zeroizing::new(value.to_string()),
            language: typed,
            names_language: true,
        }),
        NodeType::Entropy => {
            let entropy = hex::decode(value.trim()).map(Zeroizing::new);
            match entropy {
                Ok(e) if matches!(e.len(), 16 | 20 | 24 | 28 | 32) => words(&e, typed, false),
                _ => Err(ToolkitError::BadInput(
                    "--from entropy=: give 32, 40, 48, 56 or 64 hex digits (16, 20, 24, 28 or 32 \
                     bytes)"
                        .into(),
                )),
            }
        }
        NodeType::Seedqr => {
            if typed != CliLanguage::English {
                return Err(ToolkitError::Usage(
                    "seedqr= requires --language english".into(),
                ));
            }
            let phrase = mnemonic_toolkit::seedqr::decode(value)
                .map_err(|e| crate::cmd::seedqr::map_seedqr_error(e, "decode"))?;
            Ok(Seed {
                phrase: Zeroizing::new(phrase),
                language: typed,
                names_language: true,
            })
        }
        NodeType::Ms1 => {
            let card = crate::slot_ms1::resolve_ms1(value, language, "--from ms1=")?;
            let code = crate::language::bip39_to_wire_code(card.derive_language);
            let language = crate::language::wire_code_to_cli(code).unwrap_or_default();
            words(&card.entropy, language, card.emit_language.is_some())
        }
        _ => Err(ToolkitError::Internal(
            "seed_from: a kind that holds no seed".into(),
        )),
    }
}

/// For a verb that reads `phrase=` and `entropy=` by itself: an ms1 card or a
/// SeedQR becomes `phrase=` in its language, the other two pass unchanged.
pub(crate) fn as_words(
    node: NodeType,
    value: Zeroizing<String>,
    language: CliLanguage,
) -> Result<(NodeType, Zeroizing<String>, CliLanguage), ToolkitError> {
    match node {
        NodeType::Ms1 | NodeType::Seedqr => {
            let seed = seed(node, &value, typed_language(language))?;
            Ok((NodeType::Phrase, seed.phrase, seed.language))
        }
        other => Ok((other, value, language)),
    }
}

/// `--language` of a verb where clap fills in English: English may be typed or
/// filled in, so it does not contradict a card in another language.
pub(crate) fn typed_language(language: CliLanguage) -> Option<CliLanguage> {
    (language != CliLanguage::English).then_some(language)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(payload: ms_codec::Payload) -> String {
        ms_codec::encode(ms_codec::Tag::ENTR, &payload).expect("ms_codec::encode")
    }

    /// Only bare entropy, as hex or on an `entr` card, leaves the language open.
    #[test]
    fn which_seeds_name_their_language() {
        let e = vec![0x7f_u8; 16];
        let mnem = |language| {
            card(ms_codec::Payload::Mnem {
                language,
                entropy: e.clone(),
            })
        };
        let words = "legal winner thank year wave sausage worth useful legal winner thank yellow";
        for (node, value, names) in [
            (NodeType::Phrase, words.to_string(), true),
            (NodeType::Entropy, hex::encode(&e), false),
            (
                NodeType::Ms1,
                card(ms_codec::Payload::Entr(e.clone())),
                false,
            ),
            (NodeType::Ms1, mnem(0), true),
            (NodeType::Ms1, mnem(1), true),
        ] {
            let Ok(got) = seed(node, &value, None) else {
                panic!("{}: refused", node.as_str());
            };
            assert_eq!(got.names_language, names, "{}", node.as_str());
        }
    }
}
