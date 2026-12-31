//! §8.4: **read two FIELDS and ask one question.**
//!
//! Fields are certain; scripts are somebody else's job. `mt` never hands the
//! transaction to a node for validation and never evaluates the sending
//! wallet's descriptor.
//!
//! | input | source | certain? |
//! | --- | --- | --- |
//! | `nLockTime` | transaction field | **yes** |
//! | `nSequence`, per input | transaction field | **yes** |
//! | current height / MTP | `bitcoind` if reachable, else absent | yes when present |
//!
//! **This module did not exist until a spec-first review looked for it.** The
//! whole of `mt`'s locktime handling was three match arms rendering
//! `block {n}` — so both of the failures §8.4 was written to close were present
//! in the shipped binary, and the section names each of them:
//!
//! 1. **A permanent falsehood.** With no threshold branch, `nLockTime =
//!    1800000000` reported `block 1800000000` — a block some thirty thousand
//!    years out, for a plate that actually unlocks in 2027. A holder could
//!    reasonably read that as "never" and discard it.
//! 2. **False reassurance, the worst failure available here.** With no
//!    `nSequence` rule, a transaction whose every input is final — one anybody
//!    can broadcast **today** — reported `LOCKED TO BLOCK 96`.
//!
//! **`mt` states the two facts and stops.** Operator ruling: *"'may be
//! immediately spendable' is accurate but incomplete. Just say whether the
//! transaction is locked to block x and current height is y."* Two numbers side
//! by side let the operator see which case they are in; a verdict cannot
//! distinguish a lock that has passed from one that was never enforced from one
//! still years away, and all three want different responses.

use bitcoin::Transaction;

/// Below this, `nLockTime` is a **block height**; at or above it, a **Unix
/// timestamp**. From `bitcoin`'s own `LOCK_TIME_THRESHOLD`.
pub const LOCK_TIME_THRESHOLD: u32 = 500_000_000;

/// The embedded reference pair, and **the only thing the estimate uses.**
///
/// Operator ruling: *"Use embedded timestamp above only ever. It's essentially
/// constant and reasonably reliable as an estimate."* An earlier draft branched
/// on whether a node was reachable; that was removed as too complex, and the
/// simplification is worth more than the accuracy it costs:
///
/// - **The year is deterministic.** Two runs of `mt`, on any two machines, with
///   or without a node, engrave the same year for the same transaction, or none:
///   a node naming a chain other than mainnet leaves it out ([`Reference`]).
/// - **The accuracy difference is immaterial** at a granularity of one year.
/// - It removes a whole class of question — what if the node disagrees, what if
///   it is syncing.
pub const MT_REF_HEIGHT: u32 = 963_759;

/// The reference tip's **median-time-past**, not its header `nTime`.
///
/// MTP is monotonic and consensus-enforced; a header stamp is only loosely
/// constrained and may run up to two hours fast. At capture the tip's `nTime`
/// was `1787509876`, **36 minutes ahead** of its MTP — small here, unbounded in
/// general, and baking that slack into a decades-long projection would be
/// permanent.
///
/// Provenance: block 963,759,
/// `00000000000000000000b7060d74b6540e3b2accc9cb50f2a0d428b55911a455`.
pub const MT_REF_TIME: u64 = 1_787_507_701;

/// What the two fields say, once read together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lock {
    /// `nLockTime == 0`: there is nothing to enforce.
    None,
    /// A non-zero `nLockTime` that consensus will **ignore**, because every
    /// input is final.
    ///
    /// **This is the dangerous case**, and it is a field read rather than a
    /// script read, so it stays in scope.
    NotEnforced(u32),
    /// Enforced, and below the threshold: a block height.
    Height(u32),
    /// Enforced, and at or above the threshold: a Unix timestamp.
    Time(u32),
}

/// One input's BIP-68 relative lock: a FIELD read, like `nLockTime`.
///
/// BIP-68 is a consensus rule on the transaction's own fields. In a transaction
/// whose `nVersion`, read as an unsigned 32-bit integer, is 2 or more, an input
/// whose `nSequence` has bit 31 clear cannot be mined until `value` blocks (or
/// `value` x 512 seconds, when bit 22 is set) have passed since the block that
/// confirmed the coin it spends. `OP_CSV` (BIP-112) only forces the spender to
/// set that field; it is not where the lock lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Relative {
    /// The input's index, counting from 0 as everywhere else in `mt`.
    pub input: usize,
    /// The low 16 bits of `nSequence`. Never 0: a zero lock locks nothing.
    pub value: u16,
    /// Bit 22: units of 512 seconds rather than blocks.
    pub time: bool,
}

/// BIP-68's disable flag, bit 31 (`SEQUENCE_LOCKTIME_DISABLE_FLAG`).
const SEQUENCE_LOCKTIME_DISABLE_FLAG: u32 = 1 << 31;
/// BIP-68's type flag, bit 22 (`SEQUENCE_LOCKTIME_TYPE_FLAG`).
const SEQUENCE_LOCKTIME_TYPE_FLAG: u32 = 1 << 22;
/// BIP-68's value mask (`SEQUENCE_LOCKTIME_MASK`).
const SEQUENCE_LOCKTIME_MASK: u32 = 0x0000_ffff;

impl Relative {
    /// A time lock's span: BIP-68 counts it in units of 512 seconds.
    pub(crate) fn seconds(&self) -> u32 {
        u32::from(self.value) * 512
    }

    /// The lock's size, with its unit: `32768 BLOCKS` or `51200 SECONDS`.
    fn amount(&self) -> String {
        if self.time {
            format!("{} SECONDS", self.seconds())
        } else {
            format!("{} BLOCKS", self.value)
        }
    }

    /// The head of the report's row.
    pub fn row_head(&self) -> String {
        format!("RELATIVE LOCK {} ON INPUT {}", self.amount(), self.input)
    }
}

/// The widest line of the legend's lock field (§5).
const LEGEND_WIDTH: usize = 35;

/// The legend lines of one relative lock, which the inputs `on` carry. `all` says
/// that every input of the transaction does.
fn relative_legend(amount: &str, on: &[usize], all: bool) -> Vec<String> {
    let pieces = match on {
        _ if all => vec!["EACH INPUT: AFTER ITS COIN CONFIRMS".to_string()],
        [one] => vec![
            format!("ON INPUT {one}"),
            "AFTER ITS COIN CONFIRMS".to_string(),
        ],
        _ => vec![
            format!("ON INPUTS {}", input_ranges(on)),
            "AFTER EACH COIN CONFIRMS".to_string(),
        ],
    };
    let mut lines = vec![format!("RELATIVE LOCK {amount}")];
    for piece in pieces {
        match lines.last_mut() {
            Some(l) if l.len() + 1 + piece.len() <= LEGEND_WIDTH => {
                l.push(' ');
                l.push_str(&piece);
            }
            _ => lines.extend(crate::refusal::wrap(&piece, LEGEND_WIDTH)),
        }
    }
    lines
}

/// `0, 2-4, 6`: ascending indexes, a run of three or more as a range.
fn input_ranges(on: &[usize]) -> String {
    let mut parts = Vec::new();
    let mut i = 0;
    while i < on.len() {
        let mut j = i;
        while j + 1 < on.len() && on[j + 1] == on[j] + 1 {
            j += 1;
        }
        if j - i >= 2 {
            parts.push(format!("{}-{}", on[i], on[j]));
            i = j + 1;
        } else {
            parts.push(on[i].to_string());
            i += 1;
        }
    }
    parts.join(", ")
}

/// Every input's BIP-68 relative lock, in input order.
///
/// Bitcoin Core's `CalculateSequenceLocks`: enforced only when
/// `static_cast<uint32_t>(tx.version) >= 2`; an input with the disable flag set
/// carries none; the value is `nSequence & 0xffff`. A value of 0 "indicates an
/// input which can be included in any block" (BIP-68), so it is not a lock and
/// is not reported. A coinbase transaction is exempt (BIP-68).
pub fn read_relative(tx: &Transaction) -> Vec<Relative> {
    // The SIGNED field read unsigned, as Core compares it: a version with the
    // high bit set is >= 2 there.
    if (tx.version.0 as u32) < 2 || tx.is_coinbase() {
        return Vec::new();
    }
    tx.input
        .iter()
        .enumerate()
        .filter_map(|(n, i)| {
            let seq = i.sequence.0;
            if seq & SEQUENCE_LOCKTIME_DISABLE_FLAG != 0 {
                return None;
            }
            let value = (seq & SEQUENCE_LOCKTIME_MASK) as u16;
            (value != 0).then_some(Relative {
                input: n,
                value,
                time: seq & SEQUENCE_LOCKTIME_TYPE_FLAG != 0,
            })
        })
        .collect()
}

/// Whether the reference pair, which is MAINNET's, speaks about the chain this
/// transaction is for: it gates the season and the below-reference warning.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Reference {
    /// No node: the chain is not known, and the warning says "If this is a
    /// mainnet transaction,".
    #[default]
    NoNode,
    /// A node naming mainnet. Also a node that named no chain mt knows.
    Mainnet,
    /// A node naming another chain: no season and no warning.
    OtherChain,
}

impl Reference {
    /// From what a node said about its chain; `None` when there is no node.
    pub(crate) fn of(reply: Option<crate::node::ChainReply>) -> Self {
        use crate::node::ChainReply;
        match reply {
            None => Self::NoNode,
            Some(ChainReply::Known(bitcoin::Network::Bitcoin))
            | Some(ChainReply::Unrecognised | ChainReply::NotSaid) => Self::Mainnet,
            Some(ChainReply::Known(_)) => Self::OtherChain,
        }
    }
}

/// Both readings of the lock fields: `nLockTime` (with every input's
/// `nSequence` deciding whether it is enforced) and each input's BIP-68
/// relative lock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Locks {
    /// What `nLockTime` says.
    pub absolute: Lock,
    /// Each input's relative lock, in input order. Empty when none is set.
    pub relative: Vec<Relative>,
    /// How many inputs the transaction has, locked or not.
    pub inputs: usize,
    /// Whether the mainnet reference pair applies. Set once a node has been
    /// asked; [`read`] knows of none.
    pub reference: Reference,
}

#[cfg(test)]
impl From<Lock> for Locks {
    fn from(absolute: Lock) -> Self {
        Self {
            absolute,
            relative: Vec::new(),
            inputs: 0,
            reference: Reference::NoNode,
        }
    }
}

/// Read `nLockTime`, every input's `nSequence` and the version, and say what
/// they mean.
pub fn read(tx: &Transaction) -> Locks {
    Locks {
        absolute: read_absolute(tx),
        relative: read_relative(tx),
        inputs: tx.input.len(),
        reference: Reference::NoNode,
    }
}

/// Read `nLockTime` and every input's `nSequence`, and say what they mean.
///
/// **`nSequence` is not optional.** `nLockTime` is enforced only when at least
/// one input has `nSequence != 0xFFFFFFFF`; a transaction with every input final
/// ignores its locktime entirely.
pub fn read_absolute(tx: &Transaction) -> Lock {
    let lt = tx.lock_time.to_consensus_u32();
    if lt == 0 {
        return Lock::None;
    }
    let enforced = tx.input.iter().any(|i| i.sequence.0 != 0xFFFF_FFFF);
    if !enforced {
        return Lock::NotEnforced(lt);
    }
    if lt < LOCK_TIME_THRESHOLD {
        Lock::Height(lt)
    } else {
        Lock::Time(lt)
    }
}

/// What the chain says, when a node is reachable. **Compare like with like:** a
/// height against the chain height, a timestamp against the chain's
/// median-time-past.
#[derive(Debug, Clone, Copy, Default)]
pub struct Chain {
    /// Current block height.
    pub height: Option<u64>,
    /// Current median-time-past — the monotonic, consensus-enforced figure,
    /// never the loosely-constrained header stamp.
    pub mtp: Option<u64>,
}

impl Lock {
    /// The **`stderr` report** row, in §8.4's own spellings.
    ///
    /// Five of them, and no sixth: `mt` may not invent one.
    fn report_row(&self, chain: Chain) -> String {
        match *self {
            Lock::None => match chain.height {
                Some(h) => format!("NO TIMELOCK                      current height {h}"),
                None => {
                    "NO TIMELOCK                      current height unknown (no node)".to_string()
                }
            },
            // The report says NOT ENFORCED and names the value; the LEGEND says
            // NO TIMELOCK. §8.4 gives this state both spellings, on two
            // different surfaces, and never says so -- see `legend`.
            Lock::NotEnforced(n) => {
                format!("nLockTime {n} present but NOT ENFORCED (all inputs final)")
            }
            Lock::Height(n) => match chain.height {
                Some(h) => format!("LOCKED TO BLOCK {n}          current height {h}"),
                None => format!("LOCKED TO BLOCK {n}          current height unknown (no node)"),
            },
            Lock::Time(t) => match chain.mtp {
                Some(m) => format!(
                    "LOCKED UNTIL {}   current MTP {}",
                    iso_minutes(u64::from(t)),
                    iso_minutes(m)
                ),
                None => format!(
                    "LOCKED UNTIL {}   current MTP unknown (no node)",
                    iso_minutes(u64::from(t))
                ),
            },
        }
    }

    /// The **engraved legend** form, which is a different surface and a
    /// different set of words.
    ///
    /// **The height is the fact; the season is the courtesy.** A height alone is
    /// meaningless to a human and a season alone is unverifiable, so the plate
    /// carries both and a reader can always fall back to the number.
    ///
    /// `NO TIMELOCK` is reserved for `nLockTime = 0` **or all inputs final**,
    /// and only when no input carries a BIP-68 relative lock — [`Locks::legend`]
    /// decides that, so this is never engraved alone beside a relative lock.
    /// Engraving `IMMEDIATELY SPENDABLE` instead would be a positive claim about
    /// spendability that `mt` cannot substantiate: it does not evaluate scripts.
    fn legend(&self, reference: Reference) -> String {
        match *self {
            // Both states, one spelling, 11 characters, normative everywhere.
            Lock::None | Lock::NotEnforced(_) => "NO TIMELOCK".to_string(),
            // A season projected from mainnet's pair says nothing of another
            // chain's heights.
            Lock::Height(n) => {
                match season_year(n).filter(|_| reference != Reference::OtherChain) {
                    // A lock already behind this build's reference gets the height
                    // and NO estimate: there is no future date to name, and a past
                    // year on steel is worse than silence.
                    None => format!("LOCKED TO BLOCK {n}"),
                    Some((season, year)) => format!("LOCKED TO BLOCK {n} ~{season} {year}"),
                }
            }
            Lock::Time(t) => format!("LOCKED UNTIL {}", iso_minutes(u64::from(t))),
        }
    }

    /// §8.4's negative-subtraction warning: the lock height passed before this
    /// build's reference, so there is no future date to estimate.
    fn below_reference_warning(&self) -> Option<crate::refusal::Warning> {
        let Lock::Height(n) = *self else { return None };
        if n >= MT_REF_HEIGHT {
            return None;
        }
        Some(crate::refusal::Warning::new(
            format!("nLockTime {n} is BELOW this build's reference height {MT_REF_HEIGHT}."),
            "This transaction is not meaningfully time-locked -- its lock height \
             passed before mt was built. Treat it as spendable now.",
        ))
    }
}

impl Locks {
    /// Whether nothing locks this transaction: no enforced `nLockTime` and no
    /// relative lock on any input.
    pub fn is_unlocked(&self) -> bool {
        matches!(self.absolute, Lock::None | Lock::NotEnforced(_)) && self.relative.is_empty()
    }

    /// The **`stderr` report** rows: §8.4's `nLockTime` spelling, then one
    /// `RELATIVE LOCK` row per relative-locked input.
    ///
    /// `NO TIMELOCK` is never printed beside a relative lock: with
    /// `nLockTime = 0` the relative rows are the whole answer. A relative row
    /// carries no `current height` clause, because the chain height alone says
    /// nothing about a lock counted from the confirmation of the coin an input
    /// spends. With `nLockTime = 0` the height a node gave is its own last row,
    /// since no `nLockTime` row is there to carry it.
    pub fn report_rows(&self, chain: Chain) -> Vec<String> {
        let mut rows = Vec::new();
        if self.absolute != Lock::None || self.relative.is_empty() {
            rows.push(self.absolute.report_row(chain));
        }
        for r in &self.relative {
            rows.push(format!("{}  after its coin confirms", r.row_head()));
        }
        // BIP-68 counts a 512-second lock in median-time-past (BIP-113's),
        // not from the time stamp of the block that confirmed the coin.
        if self.relative.iter().any(|r| r.time) {
            rows.push("SECONDS are measured by the median time of past blocks".to_string());
        }
        if self.absolute == Lock::None && !self.relative.is_empty() {
            if let Some(h) = chain.height {
                rows.push(format!("current height {h}"));
            }
        }
        // A node gave the chain's figures, and mt compared none of them with
        // a relative lock: say so beside `STATUS LIVE`.
        if !self.relative.is_empty() && (chain.height.is_some() || chain.mtp.is_some()) {
            rows.push("mt did not check the relative lock".to_string());
        }
        rows
    }

    /// The **engraved legend** lines: the `nLockTime` line, then each different
    /// relative lock once, in input order, with its inputs and what it is counted
    /// from, no line of a relative lock wider than [`LEGEND_WIDTH`] (the
    /// `nLockTime` line with a height of seven digits and a season has 36
    /// characters). The `nLockTime` line is dropped only where it would read
    /// `NO TIMELOCK` beside a relative lock, which would put a falsehood on
    /// steel.
    pub fn legend(&self) -> Vec<String> {
        let mut lines = Vec::new();
        let absolute_locks = !matches!(self.absolute, Lock::None | Lock::NotEnforced(_));
        if absolute_locks || self.relative.is_empty() {
            lines.push(self.absolute.legend(self.reference));
        }
        let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
        for r in &self.relative {
            let amount = r.amount();
            match groups.iter_mut().find(|(a, _)| *a == amount) {
                Some((_, on)) => on.push(r.input),
                None => groups.push((amount, vec![r.input])),
            }
        }
        for (amount, on) in &groups {
            let all = self.inputs >= 2 && on.len() == self.inputs;
            lines.extend(relative_legend(amount, on, all));
        }
        lines
    }

    /// An `nLockTime` that locks nothing, because every input is final. The report's
    /// row says it too, but `--quiet` drops the row, and the plate says `NO TIMELOCK`.
    pub fn not_enforced_warning(&self) -> Option<crate::refusal::Warning> {
        let Lock::NotEnforced(n) = self.absolute else {
            return None;
        };
        let until = if n < LOCK_TIME_THRESHOLD {
            format!("block {n}")
        } else {
            iso_minutes(u64::from(n))
        };
        Some(crate::refusal::Warning::new(
            format!("the time lock does NOT work: nLockTime {n} is ignored."),
            format!(
                "Every input has the sequence number 0xffffffff, and then Bitcoin does not \
                 look at nLockTime. Whoever holds the plate does not have to wait (or can never \
                 send it, where the script of a coin asks for a time lock itself). If the \
                 payment is meant to wait until {until}, do not cut the plate: build the \
                 transaction again with the sequence number 0xfffffffe in at least one input, \
                 and sign it. Then destroy every copy of this one, for it may still be sent at \
                 once."
            ),
        ))
    }

    /// §8.4's negative-subtraction warning. When an input also carries a
    /// relative lock, the warning does not say "spendable now": that lock
    /// still binds.
    pub fn below_reference_warning(&self) -> Option<crate::refusal::Warning> {
        if self.reference == Reference::OtherChain {
            return None;
        }
        let mut w = self.absolute.below_reference_warning()?;
        if !self.relative.is_empty() {
            w.body = "Its nLockTime passed before mt was built, but this transaction also \
                      carries a RELATIVE LOCK (see the LOCKTIME row), which still binds."
                .to_string();
        }
        if self.reference == Reference::NoNode {
            w.headline = format!("If this is a mainnet transaction, {}", w.headline);
        }
        Some(w)
    }
}

/// Project a height to a season and year, using the embedded pair and nothing
/// else.
///
/// ```text
/// estimated unlock = MT_REF_TIME + (target − MT_REF_HEIGHT) × 600 s
/// ```
///
/// `None` when the target is at or below the reference — a negative subtraction
/// has no future date to name.
///
/// **Stated to the YEAR, deliberately.** Ten minutes is a target, not a rate;
/// the reference pair ages; and the number is engraved, so a projection
/// presented as a fact is the mistake §9 refuses for fiat figures. The `~` marks
/// the whole estimate as approximate.
pub fn season_year(target: u32) -> Option<(&'static str, i64)> {
    if target < MT_REF_HEIGHT {
        return None;
    }
    let secs = MT_REF_TIME + u64::from(target - MT_REF_HEIGHT) * 600;
    let (y, m, _) = civil_from_unix(secs);
    // NORTHERN-HEMISPHERE meteorological quarters, by ruling. A reader in Sydney
    // is wrong by about six months -- bounded and small, because the mandatory
    // height sits beside it and is unambiguous everywhere.
    let season = match m {
        3..=5 => "SPRING",
        6..=8 => "SUMMER",
        9..=11 => "FALL",
        _ => "WINTER",
    };
    Some((season, y))
}

/// `YYYY-MM-DDTHH:MMZ`.
pub fn iso_minutes(secs: u64) -> String {
    let (y, m, d) = civil_from_unix(secs);
    let sod = secs % 86_400;
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}Z",
        sod / 3600,
        (sod % 3600) / 60
    )
}

/// Civil date from a Unix timestamp — Howard Hinnant's `civil_from_days`.
///
/// Written out rather than pulled in: a date library is a dependency, an
/// engraved year is forever, and this is twelve lines with a pinned test.
fn civil_from_unix(secs: u64) -> (i64, u32, u32) {
    let z = (secs / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The reference pair must render as the timestamp its comment claims.
    /// **A constant whose comment states a date acquires a way to be wrong for
    /// free**, and this one is engraved-adjacent.
    #[test]
    fn the_reference_pair_renders_as_its_documented_date() {
        assert_eq!(iso_minutes(MT_REF_TIME), "2026-08-23T17:55Z");
    }

    #[test]
    fn civil_dates_match_known_values() {
        assert_eq!(iso_minutes(0), "1970-01-01T00:00Z");
        assert_eq!(iso_minutes(1_000_000_000), "2001-09-09T01:46Z");
        assert_eq!(iso_minutes(1_800_000_000), "2027-01-15T08:00Z");
    }

    /// §8.4's worked example, block 1,383,520 — and **the spec's own answer for
    /// it is off by one season under the spec's own algorithm.**
    ///
    /// §5 and §8.4 both render it `~FALL 2034`. Computing it as ruled —
    /// `MT_REF_TIME + (1_383_520 − MT_REF_HEIGHT) × 600` — gives
    /// **2034-08-16**, which is SUMMER under the northern meteorological
    /// quarters §8.4 also rules. The projection lands **15 days** from the
    /// September boundary, and §8.4 anticipates exactly this: *"The exception is
    /// a projection landing near a season boundary, which can tip"*, against a
    /// measured drift of *"+16 to −34 days"* over this very span.
    ///
    /// So the algorithm is pinned here and the example is filed as a spec
    /// defect. **This is the case the spec built its own escape hatch for** —
    /// the height is the fact and the season is the courtesy, which is why the
    /// height is mandatory and the estimate carries a `~`.
    #[test]
    fn the_worked_example_projects_to_summer_not_the_spec_s_fall() {
        assert_eq!(season_year(1_383_520), Some(("SUMMER", 2034)));
        // The projection itself, so a future reader can check the seasons table
        // rather than re-deriving the arithmetic.
        let secs = MT_REF_TIME + u64::from(1_383_520u32 - MT_REF_HEIGHT) * 600;
        assert_eq!(iso_minutes(secs), "2034-08-16T18:05Z");
    }

    /// The boundary itself, both sides, so the season table cannot drift.
    #[test]
    fn the_season_boundaries_are_the_meteorological_quarters() {
        for (iso, want) in [
            ("2034-03-01", "SPRING"),
            ("2034-05-31", "SPRING"),
            ("2034-06-01", "SUMMER"),
            ("2034-08-31", "SUMMER"),
            ("2034-09-01", "FALL"),
            ("2034-11-30", "FALL"),
            ("2034-12-01", "WINTER"),
            ("2035-02-28", "WINTER"),
        ] {
            // Find a height whose projection lands on that civil day.
            let target = days_to_unix(iso);
            // CEILING division: truncating lands the projection a few minutes
            // BEFORE midnight, i.e. on the previous day -- which for a boundary
            // date is the previous SEASON, and the test would be asserting the
            // wrong side of the line it exists to pin.
            let h = MT_REF_HEIGHT + ((target - MT_REF_TIME).div_ceil(600)) as u32;
            let (season, _) = season_year(h).unwrap();
            assert_eq!(season, want, "{iso} projected to {season}");
        }
    }

    /// `YYYY-MM-DD` at midnight UTC, for the boundary table above.
    fn days_to_unix(iso: &str) -> u64 {
        let (y, rest) = iso.split_once('-').unwrap();
        let (m, d) = rest.split_once('-').unwrap();
        let (y, m, d): (i64, i64, i64) =
            (y.parse().unwrap(), m.parse().unwrap(), d.parse().unwrap());
        // Inverse of civil_from_unix: Hinnant's days_from_civil.
        let y2 = if m <= 2 { y - 1 } else { y };
        let era = y2.div_euclid(400);
        let yoe = y2 - era * 400;
        let mp = if m > 2 { m - 3 } else { m + 9 };
        let doy = (153 * mp + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        ((era * 146_097 + doe - 719_468) * 86_400) as u64
    }

    #[test]
    fn a_height_below_the_reference_has_no_estimate() {
        assert_eq!(season_year(MT_REF_HEIGHT - 1), None);
        assert_eq!(season_year(900_000), None);
    }

    fn tx_with(version: i32, sequences: &[u32], lock_time: u32) -> Transaction {
        use bitcoin::hashes::Hash as _;
        use bitcoin::{OutPoint, Sequence, TxIn, Txid};
        Transaction {
            version: bitcoin::transaction::Version(version),
            lock_time: bitcoin::absolute::LockTime::from_consensus(lock_time),
            input: sequences
                .iter()
                .enumerate()
                .map(|(n, s)| TxIn {
                    previous_output: OutPoint {
                        txid: Txid::from_byte_array([7; 32]),
                        vout: n as u32,
                    },
                    sequence: Sequence(*s),
                    ..TxIn::default()
                })
                .collect(),
            output: vec![],
        }
    }

    /// mt-t1-t2-unpinned-conditions: the one input of a coinbase transaction
    /// spends nothing, and its `nSequence` is no relative lock.
    #[test]
    fn mt_t1_t2_unpinned_conditions_coinbase() {
        let mut tx = tx_with(2, &[0x0000_0090], 0);
        tx.input[0].previous_output = bitcoin::OutPoint::null();
        assert!(read(&tx).relative.is_empty());
    }

    /// mt-t1-coinbase-per-input: the exemption is the coinbase TRANSACTION's.
    /// A null outpoint beside another input does not make one.
    #[test]
    fn mt_t1_coinbase_per_input() {
        let mut tx = tx_with(2, &[0x0000_0090, 0x0000_0090], 0);
        tx.input[0].previous_output = bitcoin::OutPoint::null();
        assert_eq!(read(&tx).relative.len(), 2);
    }

    /// Bug hunt 2026-11-25 T1 (engrave E2): BIP-68 is a rule on the
    /// transaction's FIELDS. A version-2 spend through an `older(32768)` path
    /// has `nLockTime = 0` and `nSequence = 0x00008000`, and it was reported and
    /// engraved `NO TIMELOCK`.
    #[test]
    fn bh1125_t1_a_relative_lock_is_read_from_nsequence() {
        let l = read(&tx_with(2, &[0x0000_8000], 0));
        assert_eq!(l.absolute, Lock::None);
        assert_eq!(
            l.relative,
            vec![Relative {
                input: 0,
                value: 32_768,
                time: false
            }]
        );
        assert_eq!(
            l.legend(),
            vec![
                "RELATIVE LOCK 32768 BLOCKS",
                "ON INPUT 0 AFTER ITS COIN CONFIRMS"
            ]
        );
        assert!(!l.is_unlocked());
        let rows = l.report_rows(Chain::default());
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert!(rows[0].starts_with("RELATIVE LOCK 32768 BLOCKS ON INPUT 0"));
        assert!(!rows.concat().contains("NO TIMELOCK"));
    }

    /// Bit 22 selects units of 512 seconds; the value is the low 16 bits, and
    /// the bits between are ignored (BIP-68: "a mask of 0x0000ffff MUST be
    /// applied").
    #[test]
    fn bh1125_t1_bit_22_is_units_of_512_seconds_and_only_16_bits_count() {
        let l = read(&tx_with(2, &[0x0040_0064 | 0x0001_0000], 0));
        assert_eq!(
            l.legend(),
            vec![
                "RELATIVE LOCK 51200 SECONDS",
                "ON INPUT 0 AFTER ITS COIN CONFIRMS"
            ]
        );
    }

    /// What is NOT a relative lock: version 1 (BIP-68 does not apply), the
    /// disable flag (bit 31), a zero value, and a final input.
    #[test]
    fn bh1125_t1_what_is_not_a_relative_lock() {
        for (version, seq) in [
            (1, 0x0000_8000),
            (2, 0x8000_8000),
            (2, 0x0000_0000),
            (2, 0x0040_0000),
            (2, 0xFFFF_FFFD),
            (2, 0xFFFF_FFFF),
        ] {
            let l = read(&tx_with(version, &[seq], 0));
            assert!(l.relative.is_empty(), "v{version} {seq:#010x}: {l:?}");
            assert_eq!(l.legend(), vec!["NO TIMELOCK"], "v{version} {seq:#010x}");
        }
        // Core reads the signed version UNSIGNED: a high-bit version is >= 2.
        let l = read(&tx_with(-1, &[0x0000_0010], 0));
        assert_eq!(
            l.legend(),
            vec![
                "RELATIVE LOCK 16 BLOCKS ON INPUT 0",
                "AFTER ITS COIN CONFIRMS"
            ]
        );
    }

    /// Both locks at once: the `nLockTime` line stays, and each locked input
    /// gets its own line, numbered from 0.
    #[test]
    fn bh1125_t1_absolute_and_relative_locks_are_both_stated() {
        let l = read(&tx_with(2, &[0xFFFF_FFFD, 0x0000_0090], 1_383_520));
        assert_eq!(
            l.legend(),
            vec![
                "LOCKED TO BLOCK 1383520 ~SUMMER 2034".to_string(),
                "RELATIVE LOCK 144 BLOCKS ON INPUT 1".to_string(),
                "AFTER ITS COIN CONFIRMS".to_string(),
            ]
        );
        let rows = l.report_rows(Chain::default());
        assert!(rows[0].starts_with("LOCKED TO BLOCK 1383520"), "{rows:?}");
        assert!(
            rows[1].starts_with("RELATIVE LOCK 144 BLOCKS ON INPUT 1"),
            "{rows:?}"
        );
    }

    /// The below-reference warning must not say "spendable now" while a
    /// relative lock still binds.
    #[test]
    fn bh1125_t1_below_reference_warning_does_not_say_spendable_beside_a_relative_lock() {
        let plain = read(&tx_with(2, &[0xFFFF_FFFD], 900_000));
        let flat = |w: crate::refusal::Warning| {
            w.to_string()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        };
        let w = flat(plain.below_reference_warning().unwrap());
        assert!(w.contains("spendable now"), "{w}");
        let rel = read(&tx_with(2, &[0x0000_0090], 900_000));
        let w = flat(rel.below_reference_warning().unwrap());
        assert!(!w.contains("spendable"), "{w}");
        assert!(w.contains("RELATIVE LOCK"), "{w}");
    }

    /// The threshold is the difference between a block number and a date, and
    /// getting it backwards engraves a falsehood that outlives the plate.
    #[test]
    fn the_threshold_decides_height_versus_timestamp() {
        assert_eq!(LOCK_TIME_THRESHOLD, 500_000_000);
    }
}
