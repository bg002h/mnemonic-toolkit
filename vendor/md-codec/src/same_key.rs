//! Whether two keys of a wallet give one public key.
//!
//! A wallet names k of n keys, and each key must be its own. Two keys that give
//! the same public key at one address let one signer fill both places there.
//! That does not need the same extended key twice: `X/<0;5>/*` beside the
//! extended key of `X/5` at `/*` is one key on the change chain, and `X/<0;1>`
//! beside `X/*` is one key at address 0.
//!
//! [`KeyAtSteps::same_key_as`] is the one rule, for cards and for descriptors;
//! [`same_key_slots`] asks it for each pair of a card's slots.
//!
//! - Two keys are the same when they give one public key at the same chain and
//!   the same address index.
//! - Alternatives are compared position by position. A key without any takes
//!   its steps on every chain. So `<0;1>` and `<1;0>` of one extended key never
//!   meet.
//! - A child number where the other key has its wildcard meets it at that index.
//! - A hardened step below an extended public key cannot be derived, so it is
//!   compared as written: `0h` and `0` are two steps. Of an extended key and
//!   another one made from it through a hardened step nobody can tell without
//!   the private key; they count as two.
//!
//! One person who holds several keys is no such case: accounts of one seed,
//! equal fingerprints, and one extended key at steps that never meet are
//! different keys. Neither the fingerprint nor the origin is looked at.

use crate::encode::Descriptor;
use crate::use_site_path::UseSitePath;
use bitcoin::NetworkKind;
use bitcoin::bip32::{ChainCode, ChildNumber, Fingerprint, Xpub};
use bitcoin::secp256k1::{PublicKey, Secp256k1};

/// The first child number that is hardened.
const HARDENED: u32 = 1 << 31;

/// One derivation step below an extended public key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// A child number.
    Child {
        /// The number as written, without the mark for hardened.
        number: u32,
        /// Whether the step is hardened.
        hardened: bool,
    },
    /// The address index.
    Wildcard {
        /// Whether the step is hardened (`*h`).
        hardened: bool,
    },
}

/// An extended public key and the steps below it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyAtSteps {
    payload: [u8; 65],
    chains: Vec<Vec<Step>>,
    own_number: Option<u32>,
}

impl KeyAtSteps {
    /// A key by its chain code and compressed public key (32 and 33 bytes, as
    /// an md1 card holds them) and its steps, one list for each chain:
    /// `<0;1>/*` is `[[0, *], [1, *]]`. One list alone holds for every chain.
    pub fn new(payload: [u8; 65], chains: Vec<Vec<Step>>) -> Self {
        Self {
            payload,
            chains,
            own_number: None,
        }
    }

    /// A key at the steps that a card gives it.
    pub fn on_card(payload: [u8; 65], path: &UseSitePath) -> Self {
        let wildcard = Step::Wildcard {
            hardened: path.wildcard_hardened,
        };
        let chains = match &path.multipath {
            None => vec![vec![wildcard]],
            Some(alternatives) => alternatives
                .iter()
                .map(|a| {
                    let child = Step::Child {
                        number: a.value,
                        hardened: a.hardened,
                    };
                    vec![child, wildcard]
                })
                .collect(),
        };
        Self::new(payload, chains)
    }

    /// Adds the child number that the extended key's own header names. It is
    /// needed only for a key with no step at all: whether `X/*` gives it can
    /// be told by its number alone. A card does not keep it.
    #[must_use]
    pub fn with_own_number(mut self, number: u32) -> Self {
        self.own_number = Some(number);
        self
    }

    /// Whether this key and `other` give one public key at the same chain and
    /// the same address index.
    pub fn same_key_as(&self, other: &Self) -> bool {
        let chains = match (self.chains.len(), other.chains.len()) {
            (1, n) | (n, 1) => n,
            (n, m) => n.min(m),
        };
        (0..chains).any(|chain| {
            let (a, b) = (self.steps(chain), other.steps(chain));
            if a.len() < b.len() {
                meets(other, b, self, a)
            } else {
                meets(self, a, other, b)
            }
        })
    }

    fn steps(&self, chain: usize) -> &[Step] {
        match self.chains.as_slice() {
            [only] => only,
            many => &many[chain],
        }
    }
}

/// Whether two keys meet, where `upper` has as many steps as `lower` or more.
/// The steps that it has more must lead from the one extended key to the other.
fn meets(upper: &KeyAtSteps, steps: &[Step], lower: &KeyAtSteps, lower_steps: &[Step]) -> bool {
    let (above, beside) = steps.split_at(steps.len() - lower_steps.len());
    steps_meet(beside, lower_steps) && leads_to(upper, above, lower)
}

/// Whether two lists of steps of one length are the same at some address index.
fn steps_meet(a: &[Step], b: &[Step]) -> bool {
    let mut index = None; // where a wildcard meets a child number
    a.iter().zip(b).all(|(a, b)| match (plain(*a), plain(*b)) {
        (Step::Wildcard { hardened: x }, Step::Wildcard { hardened: y }) => x == y,
        (
            Step::Child {
                number,
                hardened: x,
            },
            Step::Wildcard { hardened: y },
        )
        | (
            Step::Wildcard { hardened: y },
            Step::Child {
                number,
                hardened: x,
            },
        ) => x == y && *index.get_or_insert(number) == number,
        (a, b) => a == b,
    })
}

/// A child number of 2^31 or more is a hardened step in another spelling.
fn plain(step: Step) -> Step {
    match step {
        Step::Child { number, .. } if number >= HARDENED => Step::Child {
            number: number - HARDENED,
            hardened: true,
        },
        other => other,
    }
}

/// Whether `steps` below `upper` give the extended key of `lower`.
fn leads_to(upper: &KeyAtSteps, steps: &[Step], lower: &KeyAtSteps) -> bool {
    if steps.is_empty() {
        return upper.payload == lower.payload;
    }
    let Ok(public_key) = PublicKey::from_slice(&upper.payload[32..]) else {
        return false;
    };
    let mut key = Xpub {
        network: NetworkKind::Main, // no step reads it
        depth: 0,
        parent_fingerprint: Fingerprint::default(),
        child_number: ChildNumber::from(0),
        public_key,
        chain_code: chain_code(&upper.payload),
    };
    let secp = Secp256k1::verification_only();
    for step in steps {
        let number = match plain(*step) {
            Step::Child {
                number,
                hardened: false,
            } => Some(number),
            // The last step of `upper`, above a key that has none: the one
            // index at which they can meet is the number of that key.
            Step::Wildcard { hardened: false } => lower.own_number,
            _ => None,
        };
        let child = number
            .and_then(|n| ChildNumber::from_normal_idx(n).ok())
            .and_then(|n| key.ckd_pub(&secp, n).ok());
        match child {
            Some(child) => key = child,
            None => return false,
        }
    }
    key.public_key.serialize()[..] == lower.payload[32..]
        && key.chain_code == chain_code(&lower.payload)
}

fn chain_code(payload: &[u8; 65]) -> ChainCode {
    let mut bytes = [0; 32];
    bytes.copy_from_slice(&payload[..32]);
    ChainCode::from(bytes)
}

/// The keys of a card by their slots, each at its steps; none for a template.
pub fn keys_on_card(d: &Descriptor) -> Vec<(u8, KeyAtSteps)> {
    let path_of = |slot: u8| {
        let mut own = d.tlv.use_site_path_overrides.iter().flatten();
        own.find(|(i, _)| *i == slot)
            .map_or(&d.use_site_path, |(_, path)| path)
    };
    let mut keys: Vec<(u8, KeyAtSteps)> = d
        .tlv
        .pubkeys
        .iter()
        .flatten()
        .map(|(slot, entry)| (*slot, KeyAtSteps::on_card(entry.key, path_of(*slot))))
        .collect();
    keys.sort_by_key(|(slot, _)| *slot);
    keys
}

/// The first pair of a card's slots that give one public key at the same chain
/// and address index.
///
/// It reads what the card holds and needs no origin, so it also answers for a
/// card that records none.
pub fn same_key_slots(d: &Descriptor) -> Option<(u8, u8)> {
    let slots = keys_on_card(d);
    slots.iter().enumerate().find_map(|(n, (a, key))| {
        let (b, _) = slots[n + 1..]
            .iter()
            .find(|(_, other)| key.same_key_as(other))?;
        Some((*a, *b))
    })
}
