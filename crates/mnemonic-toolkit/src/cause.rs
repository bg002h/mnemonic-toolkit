//! What a refusal or a mismatch can come from. Good cards beside a wrong or left
//! out passphrase, a wrong account, scheme or seed differ from the wallet of the
//! run as the cards of another wallet do, and the run cannot tell which it is. So
//! every text that such a run can come to names what the holder typed before it
//! blames a card, and says to keep the cards.

/// The passphrase of a run, as far as these texts speak of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Passphrase {
    Given,
    LeftOut,
    /// No seed takes part, so no passphrase does.
    NoSeed,
}

impl Passphrase {
    /// Of a run with a seed.
    pub(crate) fn of(passphrase: &str) -> Self {
        match passphrase.is_empty() {
            true => Self::LeftOut,
            false => Self::Given,
        }
    }
}

pub(crate) const CARD: &str = "a card is from another wallet";
pub(crate) const CARD_OR_KEY: &str = "a card or --cosigner key is from another wallet";

/// The words after every such text.
pub(crate) const KEEP: &str = "Keep the cards.";

/// What tells a wrong option from a wrong card, where nothing else in the text does.
pub(crate) const TELL: &str =
    "Rerun with the right options: what still differs then is from another wallet.";

/// `either --passphrase, --account or the seed is not the one this wallet was made
/// with, or a card is from another wallet`: `options` are the others beside the
/// passphrase, `last` what else it can be.
pub(crate) fn either(passphrase: Passphrase, options: &[&str], last: &str) -> String {
    let mut typed: Vec<&str> = Vec::new();
    if passphrase == Passphrase::Given {
        typed.push("--passphrase");
    }
    typed.extend(options);
    let typed = match typed.split_last() {
        Some((end, [])) => end.to_string(),
        Some((end, rest)) => format!("{} or {end}", rest.join(", ")),
        None => String::new(),
    };
    match (passphrase, typed.as_str()) {
        (Passphrase::LeftOut, "") => {
            format!("either this wallet was made with a --passphrase and none was given, or {last}")
        }
        (Passphrase::LeftOut, typed) => format!(
            "either this wallet was made with a --passphrase and none was given, or {typed} is \
             not the one it was made with, or {last}"
        ),
        (_, typed) => format!("either {typed} is not the one this wallet was made with, or {last}"),
    }
}

/// [`either`] as a line of its own.
pub(crate) fn note(passphrase: Passphrase, options: &[&str], last: &str) -> String {
    format!("note: {}. {KEEP} {TELL}", either(passphrase, options, last))
}

/// [`either`] as the first sentence of a text.
pub(crate) fn sentence(passphrase: Passphrase, options: &[&str], last: &str) -> String {
    let text = either(passphrase, options, last);
    format!("E{}", &text[1..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_typed_options_come_before_a_card() {
        assert_eq!(
            either(Passphrase::Given, &["--account", "the seed"], CARD),
            "either --passphrase, --account or the seed is not the one this wallet was made with, or a card is from another wallet"
        );
        assert_eq!(
            note(Passphrase::Given, &[], CARD),
            "note: either --passphrase is not the one this wallet was made with, or a card is from another wallet. Keep the cards. Rerun with the right options: what still differs then is from another wallet."
        );
        assert_eq!(
            sentence(Passphrase::LeftOut, &["the seed"], CARD),
            "Either this wallet was made with a --passphrase and none was given, or the seed is not the one it was made with, or a card is from another wallet"
        );
        assert_eq!(
            either(Passphrase::LeftOut, &[], CARD),
            "either this wallet was made with a --passphrase and none was given, or a card is from another wallet"
        );
        assert_eq!(
            either(Passphrase::NoSeed, &["the descriptor"], CARD),
            "either the descriptor is not the one this wallet was made with, or a card is from another wallet"
        );
    }
}
