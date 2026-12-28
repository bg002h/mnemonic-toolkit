//! What a wallet's `after(n)` means, and what the secret behind a hash path must be, in one line
//! each. The texts are the same in `md` and in `mnemonic`: this file is the same in
//! descriptor-mnemonic and in mnemonic-toolkit, and `after-lines.tsv` beside the tests holds its
//! lines.

/// A block of the main chain and its time: the chain is never taken to be below it, whatever the
/// computer's clock says.
const BLOCK: (u64, u64) = (900_000, 1_749_188_499);

/// Every time before this one has passed, whatever the computer's clock says.
const PAST_TIME: u64 = 1_750_000_000;

/// The network's aim for a block. Used for the date that is shown.
const BLOCK_SECONDS: u64 = 600;

/// 2% slower than the network's aim, so that a height is called past only when it surely is.
const SLOW_BLOCK_SECONDS: u64 = 612;

/// A lock that opens later than this is almost surely a mistake: 30 years.
const FAR_SECONDS: u64 = 30 * 31_556_952;

/// Below it, `after(n)` is a block height; from it on, a Unix time (BIP 65).
pub const FIRST_TIME: u32 = 500_000_000;

/// Is an `after(n)` surely past at `now` (Unix time)? A height is one of the main chain.
pub fn absolute_locktime_is_past(after: u32, now: u64) -> bool {
    let n = u64::from(after);
    if after < FIRST_TIME {
        let (height, time) = BLOCK;
        n < height + now.saturating_sub(time) / SLOW_BLOCK_SECONDS
    } else {
        n < now.max(PAST_TIME)
    }
}

/// The time of the computer's clock, as a Unix time.
pub fn clock_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Who asks. The two differ in what a past lock means: a mistake, or an open door.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verb {
    /// The command makes a wallet, a card or a file for a wallet program.
    Makes,
    /// The command shows, checks or restores a wallet that is there already.
    Shows,
}

const FAR: &str = "Until then nobody can use a spend path that needs it; if every path needs it, \
                   the coins are frozen. Check the number before you pay to this wallet.";

fn no_wait(kind: &str) -> String {
    format!(
        "it holds nobody back. Where a spend path has no other wait, its keys can spend from the \
         first coin on. If it should wait, use a {kind} that is still ahead. But a wallet that \
         already holds coins keeps its number: with another number it is another wallet, with \
         other addresses."
    )
}

/// The line about one `after(n)`. `test_network` is true when the command was told to work on a
/// network other than mainnet; `now` is a Unix time.
pub fn after_line(n: u32, test_network: bool, verb: Verb, now: u64) -> String {
    let past = absolute_locktime_is_past(n, now);
    if n >= FIRST_TIME {
        let is = format!("after({n}) is the Unix time {n}: {} UTC.", moment(n.into()));
        return match (past, verb) {
            (true, Verb::Makes) => format!(
                "warning: {is} That is already past, by this computer's clock: {}",
                no_wait("Unix time")
            ),
            (true, Verb::Shows) => {
                format!(
                    "note: {is} That is past, by this computer's clock: this lock is open, or opens \
                     within a few hours."
                )
            }
            (false, _) if is_far(n.into(), now) => format!("warning: {is} {FAR}"),
            (false, _) => format!("note: {is}"),
        };
    }
    let is = format!("after({n}) is block height {n}, not a date and not {n} blocks from now.");
    if test_network {
        return format!(
            "note: {is} Each test network counts its own blocks: ask a node of that network for \
             its height (getblockcount)."
        );
    }
    if past {
        return match verb {
            Verb::Makes => format!(
                "warning: {is} Bitcoin mainnet has already passed it, by this computer's clock: on \
                 mainnet {}",
                no_wait("block height")
            ),
            Verb::Shows => format!(
                "note: {is} Bitcoin mainnet has passed it, by this computer's clock: on mainnet this \
                 lock is open."
            ),
        };
    }
    let (height, time) = BLOCK;
    let opens = time + (u64::from(n) - height) * BLOCK_SECONDS;
    let (_, month, year) = date(opens);
    if is_far(opens, now) {
        format!("warning: {is} Bitcoin mainnet reaches it about the year {year}. {FAR}")
    } else if opens <= now {
        format!("note: {is} Bitcoin mainnet reaches it about now, or has just passed it.")
    } else {
        format!("note: {is} Bitcoin mainnet reaches it about {month} {year}.")
    }
}

fn is_far(opens: u64, now: u64) -> bool {
    opens > now.max(PAST_TIME) + FAR_SECONDS
}

/// The line about a wallet with a hash path. `tool` is the program that prints it.
pub fn hash_line(tool: &str, verb: Verb) -> String {
    let fact = "a hash path opens only with a secret of exactly 32 bytes (64 hex characters)";
    match verb {
        Verb::Makes => format!(
            "warning: {fact}. {tool} sees only the hash, so it cannot check that. The hash of \
             anything else, such as the text of a passphrase or the 64 characters themselves, \
             gives a path that nobody can ever spend. For a new wallet, `ms hashlock` makes a \
             secret of the right length, and its hash."
        ),
        Verb::Shows => {
            format!("note: {fact}. {tool} sees only the hash, so it cannot check that.")
        }
    }
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// The day, the month's name and the year of a Unix time, in UTC.
fn date(time: u64) -> (u64, &'static str, u64) {
    let leap = |y: u64| y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let mut days = time / 86_400;
    // 400 years of the calendar are 146,097 days.
    let mut year = 1970 + 400 * (days / 146_097);
    days %= 146_097;
    while days >= 365 + u64::from(leap(year)) {
        days -= 365 + u64::from(leap(year));
        year += 1;
    }
    let february = 28 + u64::from(leap(year));
    let lengths = [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let mut month = 0;
    while days >= lengths[month] {
        days -= lengths[month];
        month += 1;
    }
    (days + 1, MONTHS[month], year)
}

/// A Unix time as `2 January 2033, 08:00`.
fn moment(time: u64) -> String {
    let (day, month, year) = date(time);
    let (hour, minute) = (time % 86_400 / 3_600, time % 3_600 / 60);
    format!("{day} {month} {year}, {hour:02}:{minute:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every line, against the table that an independent script made.
    #[test]
    fn every_line_is_that_of_the_table() {
        let mut rows = 0;
        for row in include_str!("../tests/fixtures/after-lines.tsv").lines() {
            if row.starts_with('#') {
                continue;
            }
            let cells: Vec<&str> = row.split('\t').collect();
            let [n, network, verb, now, line] = cells[..] else {
                panic!("a row has five cells: {row}");
            };
            let verb = match verb {
                "makes" => Verb::Makes,
                "shows" => Verb::Shows,
                other => panic!("{other}"),
            };
            let got = after_line(
                n.parse().unwrap(),
                network == "test",
                verb,
                now.parse().unwrap(),
            );
            assert_eq!(got, line, "{row}");
            rows += 1;
        }
        assert_eq!(rows, ROWS);
    }

    const ROWS: usize = 864;
}
