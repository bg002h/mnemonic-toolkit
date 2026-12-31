//! The wallet that a key card (mk1) names, and what the toolkit says of it
//! (SPEC_mk1_optional_wallet_tie v0.4, 4.2, 5.1 to 5.5).
//!
//! A card may hold the ties of one or more wallets, four bytes each, or none.
//! `md_codec::compute_wallet_tie` alone works out a tie, and it needs every key.
//!
//! The verdict is on the wallet that all keys make together (its tie is `T`),
//! never on one card alone:
//!
//! | rule | the cards | verdict |
//! | --- | --- | --- |
//! | V1 | at least one names `T` | right; that card vouches for every key. A card that names only other wallets gets a warning. |
//! | V2 | none names `T`, at least one is tied | refused, or a warning under `--accept-tie-mismatch` or a matching reference |
//! | V3 | none is tied | not known: a warning, and two addresses to compare |
//!
//! A tie is a name, not a proof: it shows a mix-up. So no text here says more
//! than that a card names the wallet, and none of a card that names no wallet
//! says that anything was checked.

use crate::cause::KEEP;
use crate::error::ToolkitError;
use crate::format::{FailClass, VerifyCheck};
use bitcoin::bip32::{DerivationPath, Fingerprint};
use md_codec::Descriptor;

/// The four bytes that name a wallet.
pub(crate) type Tie = [u8; 4];

/// Whether the key cards that a run makes name the wallet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardTie {
    /// They do. A wallet without a computable address is refused (B4).
    Wallet,
    /// They do where a tie can be worked out. For a wallet shown as its file
    /// has it (`import-wallet`), which is not refused for its cards.
    WalletIfAny,
    /// They name none (`--untied`, and the copies that are compared by key).
    None,
}

impl CardTie {
    /// The ties for the key cards of `d`, a descriptor with every key.
    pub(crate) fn of(self, d: &Descriptor) -> Result<Vec<Tie>, ToolkitError> {
        match self {
            CardTie::None => Ok(vec![]),
            CardTie::WalletIfAny => Ok(md_codec::compute_wallet_tie(d).into_iter().collect()),
            CardTie::Wallet => match md_codec::compute_wallet_tie(d) {
                Ok(tie) => Ok(vec![tie]),
                // Not for a hardened step after a key: `refuse_hardened_step` came first.
                Err(md_codec::Error::WalletTieNoAddress) => Err(ToolkitError::BadInput(
                    "this wallet's first address cannot be worked out from public keys, so no \
                     card can name it; use --untied"
                        .into(),
                )),
                Err(e) => Err(e.into()),
            },
        }
    }
}

/// Ties as the texts write them: `4bb3aabd, 7cb27ebf`.
pub(crate) fn hex_list(ties: &[Tie]) -> String {
    ties.iter().map(hex::encode).collect::<Vec<_>>().join(", ")
}

/// The ties of a card as `mk decode` shows them.
pub(crate) fn ties_line(ties: &[String]) -> String {
    match ties {
        [] => "wallet_ties: none (the card names no wallet)".into(),
        _ => format!("wallet_ties: {}", ties.join(", ")),
    }
}

/// The set id of a card from its strings: the header's, else (a card in one
/// string has none) the one its content gives.
pub(crate) fn set_id(strings: &[&str], card: &mk_codec::KeyCard) -> String {
    let id = strings
        .first()
        .and_then(|s| crate::format::chunk_set_id_extract(s))
        .or_else(|| {
            let content = card.canonical_payload_bytes().ok()?;
            Some(mk_codec::derive_chunk_set_id(&content))
        });
    id.map_or_else(|| "?????".to_string(), |id| format!("{id:05x}"))
}

/// The note after `n` key cards that all name `ties` (M8, M9, B2).
pub(crate) fn cards_note(n: usize, ties: &[Tie]) -> String {
    match (n, ties.is_empty()) {
        (1, true) => "note: the card names no wallet. Nothing on it will show if it is mixed up \
                      with a card of another wallet of the same kind."
            .into(),
        (_, true) => format!(
            "note: the {n} key cards name no wallet. Nothing on them will show if one is mixed up \
             with a card of another wallet of the same kind."
        ),
        (1, false) => format!("note: the card names wallet {}", hex_list(ties)),
        (_, false) => format!("note: the {n} key cards name wallet {}", hex_list(ties)),
    }
}

/// A key card as the texts name it.
#[derive(Debug, Clone)]
pub(crate) struct NamedCard {
    /// The set id; `#1`, `#2` after it when two cards of the run share it.
    name: String,
    ties: Vec<Tie>,
    key65: [u8; 65],
    fingerprint: Option<Fingerprint>,
    path: DerivationPath,
    /// The card's content, to order cards that share a set id.
    content: Vec<u8>,
}

impl NamedCard {
    /// Whether the card names a wallet, this one or another.
    pub(crate) fn names_a_wallet(&self) -> bool {
        !self.ties.is_empty()
    }

    pub(crate) fn new(strings: &[&str], card: &mk_codec::KeyCard) -> Self {
        NamedCard {
            name: set_id(strings, card),
            ties: card.wallet_ties.clone(),
            key65: crate::synthesize::xpub_to_65(&card.xpub),
            fingerprint: card.origin_fingerprint,
            path: card.origin_path.clone(),
            content: card.canonical_payload_bytes().unwrap_or_default(),
        }
    }

    pub(crate) fn ties(&self) -> &[Tie] {
        &self.ties
    }

    /// `names 7cb27ebf` / `names no wallet`.
    fn said(&self) -> String {
        if self.ties.is_empty() {
            "names no wallet".into()
        } else {
            format!("names {}", hex_list(&self.ties))
        }
    }

    /// `75d4f (names 7cb27ebf)`.
    fn label(&self) -> String {
        format!("{} ({})", self.name, self.said())
    }

    fn names_no_wallet_note(&self) -> String {
        format!(
            "note: key card {} names no wallet; its key is one of this wallet's",
            self.name
        )
    }

    fn names_another_warning(&self, wallet: &str) -> String {
        format!(
            "warning: key card {} names another wallet ({}), not the one that these keys make. \
             That is right only if its key is also used in wallet {wallet}. Compare the first \
             two addresses with ones you know before you trust it.",
            self.name,
            hex_list(&self.ties)
        )
    }
}

/// Tell cards that share a set id apart, `#1`, `#2` in the order of their content.
pub(crate) fn number_shared_ids(cards: &mut [&mut NamedCard]) {
    let ids: Vec<(String, Vec<u8>)> = cards
        .iter()
        .map(|c| (c.name.clone(), c.content.clone()))
        .collect();
    for (i, card) in cards.iter_mut().enumerate() {
        let other = |x: &&(String, Vec<u8>)| x.0 == ids[i].0 && x.1 != ids[i].1;
        let shared = ids.iter().any(|x| other(&x));
        if shared {
            let mut lower: Vec<&Vec<u8>> = ids
                .iter()
                .filter(|x| x.0 == ids[i].0 && x.1 < ids[i].1)
                .map(|x| &x.1)
                .collect();
            lower.sort();
            lower.dedup();
            card.name = format!("{}#{}", ids[i].0, lower.len() + 1);
        }
    }
}

/// The cards in the order in which the texts list them.
fn by_id<'a>(cards: &[&'a NamedCard]) -> Vec<&'a NamedCard> {
    let mut cards = cards.to_vec();
    cards.sort_by(|a, b| (&a.name, &a.content).cmp(&(&b.name, &b.content)));
    cards
}

/// `<id> names <ties>; <id> names no wallet`.
fn facts(cards: &[&NamedCard]) -> String {
    cards
        .iter()
        .map(|c| format!("{} {}", c.name, c.said()))
        .collect::<Vec<_>>()
        .join("; ")
}

/// V2's end. The key of the seed is among the keys, and no card shows that it is
/// wrong: `causes` (a sentence of [`crate::cause`]) says so before a card is blamed.
/// One address does not do: `multi` and `sortedmulti` of the same keys can share it.
fn v2_end(causes: &str) -> String {
    format!(
        "{causes}. {KEEP} If you know that these keys belong together, add --accept-tie-mismatch, \
         and compare the first two addresses before you trust it."
    )
}

/// V2's end for a wallet of one key: the card was found to hold the seed's key.
const V2_END_ONE_KEY: &str = "A card of another wallet may be among them. If you know that these \
     keys belong together, add --accept-tie-mismatch, and compare the first two addresses before \
     you trust it.";

/// V2's end when `--cosigner @N=` placed the cards: right cards in a wrong place
/// make a wallet that no card names, and the flag would take it.
fn v2_end_placed(causes: &str) -> String {
    format!(
        "{causes}, or --cosigner @N= puts a card in the wrong place: leave every @N= out, and \
         restore takes the order that a key card names, if there is one. {KEEP} If you know that \
         these keys belong together and that each card is in its place, add \
         --accept-tie-mismatch, and compare the first two addresses before you trust it."
    )
}

fn v2_orders_end(causes: &str) -> String {
    format!(
        "{causes}, or a card is in the wrong place. {KEEP} If you know which place each card has, \
         say it with --cosigner @N=; if the wallet they then make is still named by no card, \
         --accept-tie-mismatch goes with it. Compare the first two addresses before you trust it."
    )
}

/// V3's sentence.
pub(crate) const NO_CARD_NAMES_ITS_WALLET: &str = "warning: no key card names its wallet, so \
     nothing shows that these keys belong together. Compare the first two addresses with ones you \
     know before you trust it.";

const THE_CARD_NAMES_NO_WALLET: &str = "warning: the key card names no wallet, so nothing shows \
     that it belongs to this policy. Compare the first two addresses with ones you know before you \
     trust it.";

/// What `restore` was told beside the cards.
pub(crate) struct Asked {
    /// The wallet has one key.
    pub one_key: bool,
    /// What a V2 can come from, a sentence without its point (not for one key).
    pub causes: String,
    /// The places were given with `--cosigner @N=`.
    pub placed: bool,
    /// `--accept-tie-mismatch`.
    pub accept: bool,
    /// The reference that the wallet was found by or compared with, and holds.
    pub reference: Option<Reference>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reference {
    Address,
    WalletId,
}

/// The verdict on seated keys.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// V1, and every card names the wallet or none: as good as a reference.
    Named,
    /// V1 beside a card that names only other wallets. A second address is worth
    /// a look.
    Doubtful,
    /// V2 accepted. A second address is worth a look, unless the id decided.
    Accepted { by_id: bool },
    /// V3.
    NotKnown,
    /// No key card, or a reference holds and the cards name no wallet.
    Nothing,
}

impl Verdict {
    /// Whether the first two addresses are shown: one alone can be that of
    /// another wallet of the same keys.
    pub(crate) fn wants_a_second_address(&self) -> bool {
        matches!(
            self,
            Self::NotKnown | Self::Doubtful | Self::Accepted { by_id: false }
        )
    }
}

/// An address alone does not fix a wallet: `multi` and `sortedmulti` of the same
/// keys can share it.
pub(crate) const ACCEPTED_BY_ADDRESS: &str = "Accepted, because this wallet has the address given \
     with --search-address. Another wallet of these keys can share that address: compare a second \
     one with one you know before you trust it.";

/// V1 to V3 on the wallet `d`, which holds every key, and the cards whose keys
/// are in it: the lines for stderr, or V2's refusal (exit 1).
pub(crate) fn verdict(
    d: &Descriptor,
    cards: &[&NamedCard],
    asked: &Asked,
) -> Result<(Verdict, Vec<String>), ToolkitError> {
    if cards.is_empty() {
        return Ok((Verdict::Nothing, vec![]));
    }
    let cards = by_id(cards);
    if none_is_tied(&cards) {
        // The reference shows what V3 says that nothing shows.
        if asked.reference.is_some() {
            return Ok((Verdict::Nothing, vec![]));
        }
        let sentence = if asked.one_key {
            THE_CARD_NAMES_NO_WALLET
        } else {
            NO_CARD_NAMES_ITS_WALLET
        };
        return Ok((Verdict::NotKnown, vec![sentence.to_string()]));
    }
    let tie = md_codec::compute_wallet_tie(d)?;
    let t = hex::encode(tie);
    let naming: Vec<&str> = cards
        .iter()
        .filter(|c| c.ties.contains(&tie))
        .map(|c| c.name.as_str())
        .collect();
    if naming.is_empty() {
        let said = format!(
            "the keys make wallet {t}, and no key card names it: {}.",
            facts(&cards)
        );
        let accepted = match asked.reference {
            Some(Reference::Address) => ACCEPTED_BY_ADDRESS,
            Some(Reference::WalletId) => {
                "Accepted, because this wallet has the id given with --expect-wallet-id."
            }
            None if asked.accept => {
                "Accepted by --accept-tie-mismatch. Compare the first two addresses with ones \
                 you know before you trust it."
            }
            None => {
                let end = match asked {
                    Asked { one_key: true, .. } => V2_END_ONE_KEY.to_string(),
                    Asked { placed: true, .. } => v2_end_placed(&asked.causes),
                    _ => v2_end(&asked.causes),
                };
                return Err(ToolkitError::WalletTieMismatch(format!("{said} {end}")));
            }
        };
        let by_id = asked.reference == Some(Reference::WalletId);
        return Ok((
            Verdict::Accepted { by_id },
            vec![format!("warning: {said} {accepted}")],
        ));
    }
    let ids = naming.join(", ");
    let mut out = vec![if asked.one_key {
        format!("note: the key makes wallet {t}, and the key card names it: {ids}")
    } else {
        format!(
            "note: the keys make wallet {t}, and {} of {} key cards name it: {ids}",
            naming.len(),
            cards.len()
        )
    }];
    out.extend(cards_beside(&cards, tie));
    let other = cards
        .iter()
        .any(|c| !c.ties.is_empty() && !c.ties.contains(&tie));
    let verdict = if other {
        Verdict::Doubtful
    } else {
        Verdict::Named
    };
    Ok((verdict, out))
}

/// V1's lines for the cards that do not name the wallet `tie`: those that name
/// none, then those that name others.
fn cards_beside(cards: &[&NamedCard], tie: Tie) -> Vec<String> {
    let untied = cards.iter().filter(|c| c.ties.is_empty());
    let others = cards
        .iter()
        .filter(|c| !c.ties.is_empty() && !c.ties.contains(&tie));
    let t = hex::encode(tie);
    untied
        .map(|c| c.names_no_wallet_note())
        .chain(others.map(|c| c.names_another_warning(&t)))
        .collect()
}

/// V7: `d` itself holds every key, and the keys of `cards` were compared with
/// it. V1's lines for the cards that do not name it, or one line that all do. A
/// key given that is not `d`'s (`all_match` false) has no card here: no such line.
pub(crate) fn beside_keyed_policy(
    d: &Descriptor,
    cards: &[&NamedCard],
    all_match: bool,
) -> Result<Vec<String>, ToolkitError> {
    let cards = by_id(cards);
    if none_is_tied(&cards) {
        return Ok(cards.iter().map(|c| c.names_no_wallet_note()).collect());
    }
    let tie = md_codec::compute_wallet_tie(d)?;
    let beside = cards_beside(&cards, tie);
    if !all_match || !beside.is_empty() {
        return Ok(beside);
    }
    let ids: Vec<&str> = cards.iter().map(|c| c.name.as_str()).collect();
    Ok(vec![format!(
        "note: the md1 card makes wallet {}, and {n} of {n} key cards name it: {}",
        hex::encode(tie),
        ids.join(", "),
        n = cards.len()
    )])
}

/// V2's second text: the keys fit in several orders, and no card names a wallet
/// that one of them makes.
pub(crate) fn no_order_named(orders: usize, cards: &[&NamedCard], causes: &str) -> ToolkitError {
    ToolkitError::WalletTieMismatch(format!(
        "in none of the {orders} orders in which they fit do the keys make a wallet that a key \
         card names: {}. {}",
        facts(&by_id(cards)),
        v2_orders_end(causes)
    ))
}

/// N1: the line before the refusal of a place without a key, when two tied cards
/// have no tie in common.
pub(crate) fn different_wallets_note(cards: &[&NamedCard]) -> Option<String> {
    let mut tied = by_id(cards);
    tied.retain(|c| !c.ties.is_empty());
    tied.iter().enumerate().find_map(|(i, a)| {
        let b = tied[i + 1..]
            .iter()
            .find(|b| a.ties.iter().all(|t| !b.ties.contains(t)))?;
        Some(format!(
            "note: key cards {} and {} name different wallets",
            a.name, b.name
        ))
    })
}

/// X1 to X3: more key cards than places, in the order given. `own` are the keys
/// that the seed gives; `places` is what they leave. No card is picked: they are
/// listed by the wallet they name. Faults that this list cannot part come first.
pub(crate) fn more_cards_than_places(
    places: usize,
    cards: &[&NamedCard],
    own: &[[u8; 65]],
) -> ToolkitError {
    let bad = ToolkitError::BadInput;
    for (i, c) in cards.iter().enumerate() {
        if cards[i + 1..].iter().any(|d| d.content == c.content) {
            return bad(format!(
                "key card {} was given twice: give each key card once.",
                c.label()
            ));
        }
    }
    if let Some(c) = cards.iter().find(|c| own.contains(&c.key65)) {
        return bad(format!(
            "key card {} holds the key that your seed gives, and one key fills one place: leave \
             this card out.",
            c.label()
        ));
    }
    let pairs = |fault: &dyn Fn(&NamedCard, &NamedCard) -> bool| {
        cards.iter().enumerate().find_map(|(i, a)| {
            let b = cards[i + 1..].iter().find(|b| fault(a, b))?;
            let pair = by_id(&[a, b]);
            Some((pair[0].label(), pair[1].label(), pair[0]))
        })
    };
    let one_origin = |a: &NamedCard, b: &NamedCard| {
        a.fingerprint.is_some()
            && a.fingerprint == b.fingerprint
            && a.path == b.path
            && a.key65 != b.key65
    };
    if let Some((a, b, card)) = pairs(&one_origin) {
        return bad(format!(
            "cards {a} and {b} both declare origin [{}/{}] yet carry DIFFERENT xpubs. One master \
             at one derivation path yields exactly one key, so this pair cannot both be genuine — \
             at least one card's declared origin is wrong. Seating either would reconstruct a \
             different wallet.",
            card.fingerprint.unwrap_or_default(),
            card.path
        ));
    }
    let one_key_in_a_group = |a: &NamedCard, b: &NamedCard| {
        let together = a.ties.is_empty() && b.ties.is_empty();
        a.key65 == b.key65 && (together || a.ties.iter().any(|t| b.ties.contains(t)))
    };
    if let Some((a, b, _)) = pairs(&one_key_in_a_group) {
        return bad(format!(
            "cards {a} and {b} carry the SAME extended public key, and one key fills one place: \
             supply one card per distinct key."
        ));
    }
    let names = |of: &dyn Fn(&NamedCard) -> bool| -> String {
        let named = cards.iter().filter(|c| of(c)).map(|c| c.name.as_str());
        named.collect::<Vec<_>>().join(", ")
    };
    let ties: std::collections::BTreeSet<Tie> =
        cards.iter().flat_map(|c| c.ties.iter().copied()).collect();
    let mut groups: Vec<String> = ties
        .iter()
        .map(|t| format!("{}: {}", hex::encode(t), names(&|c| c.ties.contains(t))))
        .collect();
    let untied = names(&|c| c.ties.is_empty());
    if !untied.is_empty() {
        groups.push(format!("none: {untied}"));
    }
    let s = if places == 1 { "" } else { "s" };
    let end = if ties.is_empty() {
        format!(
            "None names its wallet, so restore cannot tell which belong together. If you know an \
             address of the wallet, give each key card once and add --search-cosigner-subset and \
             --search-address. Without one, try {places} card{s} at a time, each with its place \
             (--cosigner @N=), and compare the first two addresses with ones you know."
        )
    } else {
        format!(
            "Give the cards of one wallet. A wallet made after its cards were cut can need cards \
             from another group: if a group has fewer than {places} card{s}, try it with cards of \
             the others."
        )
    };
    bad(format!(
        "{} key cards for {places} place{s}. By the wallet they name: {}. {end}",
        cards.len(),
        groups.join("; ")
    ))
}

/// No key card of the run names a wallet (V3).
pub(crate) fn none_is_tied(cards: &[&NamedCard]) -> bool {
    cards.iter().all(|c| c.ties.is_empty())
}

pub(crate) fn is_named(tie: Tie, cards: &[&NamedCard]) -> bool {
    cards.iter().any(|c| c.ties.contains(&tie))
}

/// Every `k` of the numbers `0..n`, ascending: at most `MAX_ORDERS` and one more.
pub(crate) fn subsets(n: usize, k: usize) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    let mut now: Vec<usize> = (0..k).collect();
    if k > n {
        return out;
    }
    loop {
        out.push(now.clone());
        // The last place that can still move up, and those after it behind it.
        let Some(i) = (0..k).rev().find(|&i| now[i] < n - k + i) else {
            return out;
        };
        if out.len() > MAX_ORDERS {
            return out;
        }
        let from = now[i] + 1;
        for (step, place) in now[i..].iter_mut().enumerate() {
            *place = from + step;
        }
    }
}

/// The most orders of the keys that a tie decides between. A tie has 32 bits, so
/// the chance that an order of a wrong set is named stays under one in five
/// million.
pub(crate) const MAX_ORDERS: usize = 720;

/// Every way to give each of `places` places its own key, with every key of
/// `must` used: at most `MAX_ORDERS` and one more. Before each step it asks
/// whether the rest can still be filled, so a key that fits nowhere is known at
/// once and not after every order of the others.
pub(crate) fn orders(
    places: usize,
    keys: usize,
    must: std::ops::Range<usize>,
    fits: &dyn Fn(usize, usize) -> bool,
) -> Vec<Vec<usize>> {
    let table: Vec<Vec<bool>> = (0..keys)
        .map(|k| (0..places).map(|p| fits(k, p)).collect())
        .collect();
    let mut search = Orders {
        table,
        must,
        used: vec![false; keys],
        now: Vec::with_capacity(places),
        found: Vec::new(),
        places,
    };
    search.step();
    search.found
}

struct Orders {
    /// `table[key][place]`.
    table: Vec<Vec<bool>>,
    must: std::ops::Range<usize>,
    used: Vec<bool>,
    now: Vec<usize>,
    found: Vec<Vec<usize>>,
    places: usize,
}

impl Orders {
    fn step(&mut self) {
        if self.found.len() > MAX_ORDERS || !self.can_be_filled() {
            return;
        }
        let place = self.now.len();
        if place == self.places {
            self.found.push(self.now.clone());
            return;
        }
        for key in 0..self.table.len() {
            if !self.used[key] && self.table[key][place] {
                self.used[key] = true;
                self.now.push(key);
                self.step();
                self.now.pop();
                self.used[key] = false;
            }
        }
    }

    /// Whether the places left can all be filled and the keys of `must` that are
    /// left all placed. A matching that fills every place and one that places
    /// every such key give one that does both (Mendelsohn and Dulmage).
    fn can_be_filled(&self) -> bool {
        let places: Vec<usize> = (self.now.len()..self.places).collect();
        let keys: Vec<usize> = (0..self.table.len()).filter(|k| !self.used[*k]).collect();
        let must: Vec<usize> = self.must.clone().filter(|k| !self.used[*k]).collect();
        matches_all(&places, &keys, &|p, k| self.table[k][p])
            && matches_all(&must, &places, &|k, p| self.table[k][p])
    }
}

/// Whether each of `left` can have one of `right` of its own.
fn matches_all(left: &[usize], right: &[usize], fits: &dyn Fn(usize, usize) -> bool) -> bool {
    fn place(
        l: usize,
        right: &[usize],
        fits: &dyn Fn(usize, usize) -> bool,
        taken: &mut [Option<usize>],
        tried: &mut [bool],
    ) -> bool {
        for (i, &r) in right.iter().enumerate() {
            if tried[i] || !fits(l, r) {
                continue;
            }
            tried[i] = true;
            if taken[i].is_none_or(|other| place(other, right, fits, taken, tried)) {
                taken[i] = Some(l);
                return true;
            }
        }
        false
    }
    let mut taken = vec![None; right.len()];
    left.iter()
        .all(|&l| place(l, right, fits, &mut taken, &mut vec![false; right.len()]))
}

// ---- verify-bundle's row

/// The name of the row; `[i]` follows in a multisig.
pub(crate) const ROW: &str = "mk1_wallet_tie";

/// Why a card's ties were not compared with the wallet of the bundle.
const NAMES_NO_WALLET: &str = "skipped: the card names no wallet";
const KEY_MISSING: &str = "skipped: a key is missing, so the wallet has no name yet";
const NO_FIRST_ADDRESS: &str = "skipped: this wallet's first address cannot be worked out";

/// Whether a row of `verify-bundle` is on a tie that was not compared for one of
/// these reasons (and not for a card that could not be read).
pub(crate) fn is_skipped_tie(row: &VerifyCheck) -> bool {
    let reasons = [NAMES_NO_WALLET, KEY_MISSING, NO_FIRST_ADDRESS];
    let why = row.decode_error.as_deref().unwrap_or_default();
    row.passed && row.name.starts_with(ROW) && reasons.contains(&why)
}

/// The ties of a key card, with its slot in a multisig, or why there is none to read.
pub(crate) type CardTies<'a> = (Option<usize>, Result<&'a [Tie], String>);

/// The rows `mk1_wallet_tie` for the key cards of a bundle whose wallet is
/// `wallet`.
pub(crate) fn bundle_rows(
    wallet: Result<Tie, md_codec::Error>,
    cards: &[CardTies],
) -> Vec<VerifyCheck> {
    let named = |t: &Tie| {
        cards
            .iter()
            .any(|(_, c)| c.as_ref().is_ok_and(|c| c.contains(t)))
    };
    let row = |(slot, card): &CardTies| {
        let answer: Result<(bool, String), String> = match (card, &wallet) {
            (Err(why), _) => Err(why.clone()),
            (Ok([]), _) => Err(NAMES_NO_WALLET.into()),
            (_, Err(md_codec::Error::WalletTieKeysMissing { .. })) => Err(KEY_MISSING.into()),
            (_, Err(_)) => Err(NO_FIRST_ADDRESS.into()),
            (Ok(c), Ok(t)) => {
                let (tie, ties) = (hex::encode(t), hex_list(c));
                Ok(if c.contains(t) {
                    (true, format!("the card names this wallet ({tie})"))
                } else if named(t) {
                    (
                        true,
                        format!(
                            "the card names {ties}; another card names this wallet ({tie}). That \
                             is right only if its key is also used in {tie}"
                        ),
                    )
                } else {
                    (
                        false,
                        format!("the card names {ties}; this wallet is {tie}"),
                    )
                })
            }
        };
        let name = match slot {
            Some(i) => format!("{ROW}[{i}]"),
            None => ROW.to_string(),
        };
        let (passed, detail, decode_error) = match answer {
            Ok((passed, detail)) => (passed, detail, None),
            Err(why) => (true, why.clone(), Some(why)),
        };
        VerifyCheck {
            name,
            failure: FailClass::No,
            passed,
            detail,
            decode_error,
            ..Default::default()
        }
    };
    cards.iter().map(row).collect()
}

/// What follows `result: ok` when the tie of a card was not compared.
pub(crate) fn not_compared(checks: &[VerifyCheck]) -> String {
    let skipped: Vec<&str> = checks
        .iter()
        .filter(|c| is_skipped_tie(c))
        .filter_map(|c| c.decode_error.as_deref())
        .collect();
    let untied = skipped.iter().filter(|why| **why == NAMES_NO_WALLET);
    match (untied.count(), skipped.is_empty()) {
        (_, true) => String::new(),
        (0, _) => " (wallet tie not compared)".into(),
        (1, _) => " (wallet tie not compared for 1 key card: it names no wallet)".into(),
        (n, _) => format!(" (wallet tie not compared for {n} key cards: they name no wallet)"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(places: usize, keys: usize, must: std::ops::Range<usize>, table: &[&str]) -> usize {
        orders(places, keys, must, &|k, p| table[k].as_bytes()[p] == b'x').len()
    }

    #[test]
    fn subsets_are_every_choice_once() {
        assert_eq!(subsets(3, 2), [[0, 1], [0, 2], [1, 2]]);
        assert_eq!(subsets(4, 1).len(), 4);
        assert_eq!(subsets(1, 1), [[0]]);
        assert!(subsets(1, 2).is_empty());
        assert_eq!(subsets(10, 5).len(), 252);
        assert_eq!(subsets(40, 3).len(), MAX_ORDERS + 1);
    }

    #[test]
    fn orders_are_every_seating_that_uses_each_card() {
        assert_eq!(count(3, 3, 1..3, &["xxx", "xxx", "xxx"]), 6);
        assert_eq!(count(3, 3, 1..3, &["x..", "xxx", "xxx"]), 2);
        // Two own keys for one place, two cards that must sit.
        assert_eq!(count(3, 4, 2..4, &["xxx", "xxx", "xxx", "xxx"]), 12);
        assert_eq!(count(3, 4, 2..4, &["xxx", "xxx", "x..", "x.."]), 0);
        assert_eq!(count(2, 1, 1..1, &["xx"]), 0);
        // The limit: one more than 720, never all 5040.
        assert_eq!(count(7, 7, 1..7, &["xxxxxxx"; 7]), MAX_ORDERS + 1);
    }

    /// As I3 of the step 3 review: a card that fits nowhere among many alike.
    #[test]
    fn a_key_that_fits_no_place_among_twenty_alike_is_known_at_once() {
        let mut table = vec!["x".repeat(20); 19];
        table.push(".".repeat(20));
        let refs: Vec<&str> = table.iter().map(String::as_str).collect();
        assert_eq!(count(20, 20, 1..20, &refs), 0);
    }
}
