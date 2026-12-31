//! The three mandatory `stderr` blocks, and the TTY welcome line.
//!
//! All four are things the operator actually reads, and all four were assigned
//! to no phase until R8 and R11 found them. They go to **`stderr`**, never
//! `stdout`: §0a rules that stdout carries the strings and nothing else, because
//! the output exists to be piped and the first consumer that forgets would
//! engrave a warning label as though it were a chunk.

use crate::refusal::Warning;
use std::io::IsTerminal;

/// Printed when `mt encode` is invoked with **stdin attached to a terminal**.
///
/// Without it the tool blocks on stdin with no prompt, so a new user's first
/// action looks like a hang. §10.10 names the cost plainly: *"a new user
/// concluding the tool does not work and leaving, which no other check
/// catches."*
///
/// This exists because the operator, walking the encode journey, asked *"stdin
/// doesn't mean from the command line?"* — **the confusion was the finding**.
/// **Which artifact this run produced**, for the blocks whose wording depends
/// on it — and only those.
///
/// `mt encode` builds the `mt1` strings either way, because the pipeline is one
/// pipeline; what changes with `--qr` is what reaches **stdout**, and
/// therefore what the operator will hold. Every block below that names a
/// string, a per-string correction budget, a plate number or a way to check the
/// engraving is making a claim about the artifact, so it has to ask.
///
/// **It exists because a journey transcript, not a unit test, caught the
/// alternative.** `--qr` printed *"Type the strings back from the
/// steel and run `mt verify`"* beside a record destined for one QR plate, with
/// the whole suite green: nothing asserted on the relationship between what
/// stdout carried and what stderr described.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Form {
    /// `mt1` strings on stdout — text plates, engraved and typed back.
    Strings,
    /// One `tx:` record on stdout — a QR plate, scanned back.
    RawRecord,
}

pub fn welcome_if_tty() -> Option<String> {
    if std::io::stdin().is_terminal() {
        Some(
            concat!(
                "mt encode: reading a transaction from stdin.\n",
                "\n",
                "  Paste a finalized PSBT (base64) or a raw signed transaction (hex),\n",
                "  then press Ctrl-D on a new line. Or pass a file with --in.\n",
                "\n",
                "  A terminal keeps 4,095 characters of a pasted line (1,024 on macOS)\n",
                "  and drops the rest. Most PSBTs are longer: pass those with --in.\n",
                "\n",
                "  Nothing has happened yet.\n",
                "\n",
                "  This writes `mt1` strings to engrave BY HAND. For a SeedHammer II,\n",
                "  add --qr and pipe into `me sysw pack`.\n",
            )
            .to_string(),
        )
    } else {
        None
    }
}

/// **The BEARER warning**, carrying both halves.
///
/// §8.6 refuses inputs whose satisfaction does not bind the outputs, so in the
/// ordinary case a holder cannot redirect the money. But that check reads
/// **witness shape**, not script — §8.2's removal left no script engine — so it
/// is a structural heuristic and not a proof. Saying only the first half would
/// engrave a guarantee `mt` cannot make.
pub fn bearer_warning() -> Warning {
    Warning::new(
        "anyone holding this engraving can broadcast this transaction.",
        "mt checked that every input that needs one carries something shaped like \
         a signature committing to the outputs, so a holder should not be able to \
         send the money anywhere else. That check reads WITNESS SHAPE, not script — mt has no script \
         engine (§8.2). An exotic or hostile input CAN defeat it. Treat the \
         engraving as if a holder could take the funds.",
    )
}

/// **The plate dies with its coins**: it is good only while every coin that
/// `tx` spends stays unspent. Names each coin, and says how to keep them and how
/// to look later.
pub fn coins_warning(tx: &bitcoin::Transaction) -> Warning {
    let coins = tx
        .input
        .iter()
        .map(|i| format!("{}:{}", i.previous_output.txid, i.previous_output.vout))
        .collect::<Vec<_>>()
        .join("\n");
    Warning::new(
        "the plate is good only while every coin it spends stays unspent.",
        format!(
            "If one of them is spent in another transaction, the plate is worthless, and nothing on it shows that. A wallet picks its coins by itself, so an ordinary payment can do it. The coins:\n\
             \n\
             {coins}\n\
             \n\
             Freeze them in every wallet program that can spend them. A freeze is kept in that program only: it is gone when the wallet is restored, or opened in another one. If one of them is spent all the same, sign a new transaction and cut new plates. Money that arrives later is not on this plate either.\n\
             \n\
             Look now and then whether they are still there. With a node of your own, ask for each coin, with its txid and the number after the colon:\n\
             \n\
             bitcoin-cli gettxout <txid> <number>\n\
             \n\
             It prints the coin while it is unspent. If it prints nothing, the coin is spent (perhaps by this very payment), or the transaction that makes the coin has not been sent yet, or the node has not caught up, or it is on another network. Find out which before you cut new plates."
        ),
    )
}

/// **What correction does and does not cover** — printed ALWAYS, before cutting.
///
/// Nothing else in `mt`'s output contradicts the impression that "error
/// correction" has the operator covered, and §1.8's zero-redundancy ruling lives
/// only in the spec. The counting instruction is the operator's own check on the
/// damage BCH cannot touch: losing your place, skipping a glyph, doubling one —
/// which presents as total garbage rather than "four errors I can fix", yet is
/// trivially detectable by counting.
pub fn correction_coverage(lengths: &[usize]) -> Warning {
    let mut spans: Vec<String> = Vec::new();
    let mut i = 0;
    while i < lengths.len() {
        let mut j = i;
        while j + 1 < lengths.len() && lengths[j + 1] == lengths[i] {
            j += 1;
        }
        spans.push(if i == j {
            format!("string {} is {}", i + 1, lengths[i])
        } else {
            format!("strings {}-{} are {}", i + 1, j + 1, lengths[i])
        });
        i = j + 1;
    }
    Warning::new(
        "before you cut: mt corrects up to 4 wrong CHARACTERS per string.",
        format!(
            "It cannot repair a MISSING or EXTRA character — those shift every \
             symbol after them. Count each string: {}. \
             \n\nIt cannot repair a missing STRING — or a lost PLATE — either. There is no \
             redundancy: all {} strings are required. To survive losing one, cut \
             a second copy — mt will not do it for you.",
            spans.join(", "),
            lengths.len()
        ),
    )
}

/// **Verify the STEEL, not this output.**
///
/// After `encode` succeeds the operator holds two copies of the same strings:
/// the ones on stdout and the ones they cut. Verifying the file proves nothing
/// about the engraving — it re-checks `mt`'s own output, which was correct by
/// construction. The whole point of BCH is to catch what the *hand* got wrong.
pub fn verify_the_steel(form: Form) -> Warning {
    // THE COMMAND DIFFERS BECAUSE THE PLATE DOES. A QR plate has no strings to
    // type, and `mt verify` reads `mt1` — so pointing a QR operator at it names
    // a check they cannot perform. `mt inspect` over what a scanner hands back
    // is the raw-transaction subject P1 added for exactly this step, and it is
    // the command the device's own post-cut screen names.
    match form {
        Form::Strings => Warning::new(
            "when you are done, verify the ENGRAVING — not this output.",
            "Type the strings back from the steel and run:\n\n    mt verify < typed-from-steel.txt\n\n\
             That checks every byte, the signatures included, against the set number \
             in the strings; a wrong set passes about once in a million. It must \
             also print the same SIGNED COPY number as the report above. Or let mt \
             compare every byte: run this with the PSBT or hex file you engraved from in \
             place of tx.psbt, while you still have it:\n\n    \
             mt verify --transaction tx.psbt < typed-from-steel.txt\n\n\
             Verifying the file mt just produced tests nothing that can fail.",
        ),
        Form::RawRecord => Warning::new(
            "when you are done, verify the ENGRAVING — not this output.",
            "SCAN the cut symbol with an ordinary QR reader. The QR holds the raw \
             transaction bytes. If your reader saves those bytes, write them as \
             hex first. The first line keeps other users from reading the file:\n\n    \
             umask 077\n    \
             xxd -p scanned.bin > scanned.hex\n\n\
             mt refuses the unconverted bytes; that refusal says nothing against \
             the plate. Then run:\n\n    \
             mt inspect --in scanned.hex\n\n\
             It must report the same SIGNED COPY number as the report above: \
             that number covers the signatures, and a txid does not. Or let mt \
             compare every byte: run this with the PSBT or hex file you engraved \
             from in place of tx.psbt:\n\n    \
             mt encode --offline < scanned.hex | mt verify --transaction tx.psbt\n\n\
             The strings it makes on the way are not for cutting. Its last \
             line must begin `--transaction matches`. Checking the file mt just \
             produced tests nothing that can fail — and this machine has no \
             camera, so nothing but you will ever look at the plate.",
        ),
    }
}

/// §5's legend — the **suggested text an operator may cut beside their
/// strings**, printed on `stderr` by `mt encode`.
///
/// **§0a rules that `encode` prints these five fields, and nothing printed
/// them.** `--from`, `--to` and `--to-label` were accepted and silently
/// discarded for the whole of P2–P6: three of §10.10's twelve ruled flags
/// parsing into a struct nobody read. An independent spec-first review found it
/// by walking §5 and looking for the code.
///
/// **This is a SUGGESTION, not an artifact.** It goes to `stderr` because
/// stdout is the strings and nothing else, and because the layout on steel is
/// the operator's by ruling (§3b) — `mt` cannot see how strings are laid onto a
/// plate and does not try to.
///
/// The `~` on the year is load-bearing: a projection presented as a fact is the
/// mistake §9 refuses for fiat figures, and this text is cut into metal.
pub fn legend(
    tx: &bitcoin::Transaction,
    lock: &crate::locktime::Locks,
    from: Option<&str>,
    to: Option<&str>,
    to_label: Option<&str>,
    count: usize,
    form: Form,
) -> String {
    use core::fmt::Write as _;
    let outputs: Vec<u64> = tx.output.iter().map(|o| o.value.to_sat()).collect();
    let mut s = String::new();
    let _ = writeln!(
        s,
        "SUGGESTED LEGEND — cut this beside the {}. mt cannot see your\n\
         plate, so the layout is yours (§3b); these are the facts a stranger\n\
         needs BEFORE they can do anything with the steel.\n",
        match form {
            Form::Strings => "strings",
            Form::RawRecord => "symbol",
        }
    );
    let _ = writeln!(s, "    BEARER - ANYONE HOLDING THIS CAN BROADCAST IT");
    // What a stranger must be told to READ it. `mt1 codex32` on a QR plate
    // sends them looking for a string that is not there.
    let _ = writeln!(
        s,
        "    FORMAT: {}",
        match form {
            Form::Strings => "mt1 - github.com/bg002h/mnemonic-transaction",
            Form::RawRecord => "raw transaction, QR — scan it, then broadcast",
        }
    );

    let from = from.filter(|f| !f.trim().is_empty());
    let to = to.filter(|f| !f.trim().is_empty());
    let to_label = to_label.filter(|f| !f.trim().is_empty());
    match from {
        Some(f) => {
            let _ = writeln!(s, "    FROM WALLET {f}");
        }
        None => {
            let _ = writeln!(s, "    FROM WALLET ????????        <-- NOT SUPPLIED");
        }
    }

    // The destination names a WALLET, not one truncated address. A free-text
    // label is allowed only behind its own flag, because nothing can check it
    // against the transaction — the separate flag IS the ruling (§10.4): it
    // makes the label an act of assertion rather than something that appears.
    //
    // **THE AMOUNT IS ONLY PRINTED WHEN mt KNOWS IT.** The earlier version put
    // the sum of ALL outputs beside the named wallet, so a transaction sending
    // 2.0 BTC with 5.999 BTC of change read `TO alice-cold 7.99900000 BTC` —
    // a figure that is not what alice-cold receives, suggested for PERMANENT
    // STEEL. mt cannot identify change: that needs the sending wallet's
    // descriptor, which it does not have and does not ask for (§6). With one
    // output there is nothing to confuse; with more than one, mt says so
    // instead of guessing.
    let name = to.or(to_label);
    let unverified = if to.is_none() && to_label.is_some() {
        "   <-- LABEL ONLY, unverified"
    } else {
        ""
    };
    match (name, outputs.as_slice()) {
        (Some(n), [only]) => {
            let _ = writeln!(s, "    TO {n}  {}{unverified}", btc(*only));
        }
        (Some(n), _) => {
            // No amount. A wrong number on steel outlives the plate.
            let _ = writeln!(s, "    TO {n}{unverified}");
        }
        (None, [only]) => {
            let _ = writeln!(s, "    TO ????????  {}   <-- NOT SUPPLIED", btc(*only));
        }
        (None, _) => {
            let _ = writeln!(s, "    TO ????????   <-- NOT SUPPLIED");
        }
    }
    if let (Some(_), Some(label)) = (to, to_label) {
        let _ = writeln!(s, "    TO LABEL {label}   <-- LABEL ONLY, unverified");
    }
    for line in lock.legend() {
        let _ = writeln!(s, "    {line}");
    }
    let _ = writeln!(s, "    SIGNED COPY {}", crate::report::signed_copy(tx));
    // §5's `n/m` beside each engraved unit. It belongs on the PLATE, not on
    // stdout — stdout is the strings and nothing else — so it is a suggestion
    // like the rest of the legend. Without it a recoverer holding a pile of
    // steel has to decode a string to learn which one they are looking at, and
    // the header that carries the index is the part BCH repairs LAST.
    //
    // **Only for the strings form.** `mt` knows how many `mt1` strings there
    // are, and each is one engraved unit. It does NOT know how many plates a
    // raw record becomes: the device searches for a QR layout that fits, so a
    // count printed here would be a number mt invented for permanent steel.
    if form == Form::Strings && count > 1 {
        let _ = writeln!(
            s,
            "\n  ...and on EACH plate, its number:  1/{count}, 2/{count}, … {count}/{count}"
        );
    }

    // §10.4: optional, and LOUDLY WARNED when absent. A plate that does not say
    // where the money came from or where it went is one a recoverer cannot act
    // on -- and neither fact is in the transaction, so mt cannot fill them in.
    if from.is_none() || name.is_none() {
        let missing = match (from.is_none(), name.is_none()) {
            (true, true) => "FROM WALLET and TO are",
            (true, false) => "FROM WALLET is",
            _ => "TO is",
        };
        let _ = writeln!(
            s,
            "\n  {missing} NOT SUPPLIED. The transaction does not carry either\n  \
             fact — it names outpoints and scripts, not wallets — so mt cannot\n  \
             fill it in and will not guess. Supply --from / --to, or engrave the\n  \
             line by hand. A plate that says neither leaves a recoverer holding\n  \
             steel they cannot place."
        );
    }
    if outputs.len() > 1 {
        let _ = writeln!(
            s,
            "\n  NO AMOUNT on the TO line: this transaction has {} outputs and mt\n  \
             cannot tell which is the destination and which is CHANGE — that\n  \
             needs the sending wallet's descriptor, which mt never sees. Write\n  \
             the amount yourself if you want it on the plate; the report above\n  \
             lists every output.",
            outputs.len()
        );
    }
    s
}

fn btc(sats: u64) -> String {
    format!("{}.{:08} BTC", sats / 100_000_000, sats % 100_000_000)
}

/// §10.20's malleability caveat — *"somewhere a recoverer will read"*, and
/// until now nowhere at all.
///
/// A **legacy** input's signature does not commit to the `scriptSig`'s exact
/// encoding, so a third party can alter it in flight and the transaction
/// arrives with a **different txid**, still valid and still spending the same
/// coins to the same places. The engraving is then a backup of a transaction
/// that will never confirm under the name written on it — while the money moved
/// exactly as intended.
///
/// Printed at RECOVERY time, beside the txid, because that is the moment the
/// question is asked: *"my explorer says this txid does not exist — is my money
/// gone?"* The answer is usually no.
pub fn malleability_caveat() -> String {
    "          IF AN EXPLORER SAYS THIS TXID DOES NOT EXIST, check the OUTPUTS\n\
    \x20         before concluding anything. A legacy input's signature does not\n\
    \x20         commit to its own encoding, so a transaction can be altered in\n\
    \x20         flight and confirm under a DIFFERENT txid — same coins, same\n\
    \x20         destinations, different name. Search the explorer for the\n\
    \x20         destination address instead.\n"
        .to_string()
}

/// Which verb wrote the strings: it decides what the bearer warning says to do
/// with the file (`redirected_output_warning`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Writer {
    /// `mt encode`: destroy the file once the plates are cut and verified.
    Encode,
    /// `mt repair`: keep it with the damaged plates until the transaction has
    /// confirmed; never "verified" (decision 1f).
    Repair,
}

/// The output file is BEARER too, and nothing said so.
///
/// `mt` warns in detail that the INPUT file is world-readable (§8.2g) — and
/// then writes the `mt1` strings to a file it never mentions again. Those
/// strings are the engraving: `mt`'s own bearer warning says *"a finalized
/// transaction — **and the mt1 strings it becomes** — is BEARER: anyone who
/// reads it can broadcast it."*
///
/// Printed only when stdout is REDIRECTED. On a terminal the strings scroll
/// past and the advice would be noise; redirected, there is a file sitting on
/// disk that outlives the session.
///
/// The last paragraph depends on the verb ([`Writer`]). `encode`'s output can
/// be destroyed once the plates are cut and verified. `repair`'s cannot be
/// "verified" (a re-cut checked against these strings proves only that it
/// matches them, `SPEC_mt_v0_1.md` decision 1f), and the file is the record of
/// what BCH changed, so it is kept with the damaged plates until the
/// transaction has confirmed.
pub fn redirected_output_warning(
    form: Form,
    out: Option<&std::path::Path>,
    writer: Writer,
) -> crate::refusal::Warning {
    // The NOUN is the artifact that actually left. Same hazard either way; a
    // warning about "the strings" after emitting one record makes an operator
    // go looking for six of something.
    let (subject, keeps) = match form {
        Form::Strings => ("the strings", "keeps them"),
        Form::RawRecord => ("the record", "keeps it"),
    };
    let are = if form == Form::Strings {
        "they are"
    } else {
        "it is"
    };
    // WHERE IT WENT, SAID TRULY — P1 row 10. With `--out` the artifact goes to
    // a file whether or not stdout is a terminal, so "stdout is not a terminal"
    // is a sentence about a run that did not happen. The DESTROY-IT advice is
    // identical either way and is written once, below, rather than copied into
    // a second block that can drift.
    let (headline, where_it_went) = match out {
        Some(p) => (
            format!(
                "{subject} went into {} — and {are} BEARER, exactly like the plate.",
                crate::validate::shown_path("--out", p)
            ),
            if cfg!(unix) {
                "mt created that file mode 0600, so only its owner can read it \
                 today — that is what --out is for, and a shell redirect cannot do \
                 it. The mode still becomes dangerous the moment the file is \
                 copied, moved into a backup, or its parent relaxed."
            } else {
                "On this system mt sets no permissions: the file has those of its \
                 folder. Check who can read it."
            }
            .to_string(),
        ),
        None => (
            format!(
                "{subject} just left this terminal — and {are} BEARER, exactly like the plate."
            ),
            format!(
                "stdout is not a terminal, so {subject} went somewhere that \
                 {keeps} — a file, a pipe, or another program. mt did not choose \
                 that file's mode; `--out <FILE>` is the channel where it does."
            ),
        ),
    };
    let when = match writer {
        Writer::Encode => "If it landed in a FILE, destroy it once the plates are cut and verified",
        Writer::Repair => {
            "If it landed in a FILE, keep it with the damaged plates: it is the \
             record of what mt corrected. Destroy it only once the plates are \
             re-cut and this transaction has confirmed"
        }
    };
    crate::refusal::Warning::new(
        headline,
        format!(
            "{where_it_went} Wherever that is, anyone who reads it can broadcast \
         this transaction: it is the engraving, in a form that copies itself.\n\
         \n\
         {when}. On Linux `shred -u <file>` overwrites it, but not on btrfs, ZFS \
         or another file system that writes changes to a new place. macOS and \
         Windows have no command that overwrites one file: `rm -P` does nothing. \
         Deleting takes away the name; the old bytes can stay on the disk, and only \
         an encrypted disk hides them. And check it is not already \
         in a backup, a sync folder, or your editor's undo history."
        ),
    )
}

/// §6a's **encode-time** no-node warning.
///
/// A different moment from the recovery-time one, so different words: the
/// operator is standing at the machine with the plate uncut, and their decision
/// is *cut now or check first*. The recovery-time wording — *"look this txid up
/// in a block explorer"* — is useless here, because there is nothing to look up
/// yet and the choice is still open.
pub fn encode_no_node_warning(has_relative_lock: bool) -> crate::refusal::Warning {
    // mt does not compare a relative lock with when its coin confirmed, so a
    // node is not promised to answer for one.
    let relative = if has_relative_lock {
        "\n(nLockTime only: mt does not check a relative lock, with a node or without)"
    } else {
        ""
    };
    crate::refusal::Warning::new(
        "--offline: no node was asked — mt did not check the chain before you cut.",
        format!(
            "These are the questions a node would have answered, and mt has NOT:\n\
             \n\
             \x20 - are these inputs still unspent, or did something else take them?\n\
             \x20 - what fee does this actually pay?\n\
             \x20 - how far away is the locktime, in real blocks?{relative}\n\
             \n\
             Engraving takes about 21 minutes per plate and is permanent. Running \
             mt again with a node reachable takes seconds and answers all three. \
             If the inputs turn out to be spent, the plate is scrap the moment it \
             leaves the machine."
        ),
    )
}

/// §6b: no Bitcoin Core judged the signatures. `line` is
/// [`crate::node::Signatures::line`]; `mined`: because the transaction is in a block.
pub fn signatures_not_checked_warning(line: &str, mined: bool) -> crate::refusal::Warning {
    if mined {
        return crate::refusal::Warning::new(
            line,
            "A transaction in a block has been judged by the whole network.",
        );
    }
    crate::refusal::Warning::new(
        line,
        "mt sees that signatures are there. Only Bitcoin Core can tell a right one \
         from a wrong one, and a transaction with a wrong one can never be \
         broadcast. Before you cut, run mt again where bitcoin-cli reaches a node \
         that has the coins: Bitcoin Core 22.0 or newer (28.0 for a pay-to-anchor \
         input), on this transaction's network.",
    )
}

/// W6: encode-time warning when an input is null, its parent confirmed, and the
/// node has not reported a synced `-txindex` (architect mt-node-tristate-i1).
pub fn encode_index_not_synced_warning() -> crate::refusal::Warning {
    crate::refusal::Warning::new(
        "the node has not reported its -txindex synced — mt cannot tell whether this transaction is already mined.",
        "An input is not in the UTXO set and its parent is confirmed. Either \
         this transaction is already in a block (it spent the input itself, \
         and there is nothing left to engrave), or someone else spent the \
         input (the plate would be scrap). Only a synced -txindex tells the \
         two apart, and this node has not reported one.\n\
         \n\
         Do not build a replacement transaction on this answer: if this one \
         is already mined, a replacement pays twice. Engraving takes about 21 \
         minutes per plate and is permanent. Run mt again once getindexinfo \
         shows the txindex synced. Bitcoin Core before 0.21 has no \
         getindexinfo, so that never happens there: point mt at Bitcoin Core \
         0.21 or newer with -txindex.",
    )
}

/// W2: encode-time warning when a node was reachable but did not answer every
/// question (architect mt-node-tristate-i1).
pub fn encode_node_unanswered_warning() -> crate::refusal::Warning {
    crate::refusal::Warning::new(
        "the node did not answer every question — mt could not check every input before you cut.",
        "A bitcoind was reachable, but at least one call failed or returned a \
         reply mt could not read, so for at least one input mt has NOT \
         answered:\n\
         \n\
         \x20 - is it still unspent, or did something else take it?\n\
         \x20 - what is its value, and so what fee does this actually pay?\n\
         \n\
         Engraving takes about 21 minutes per plate and is permanent. Check \
         the node and its replies, then run mt \
         again; that takes seconds. If an input turns out to be spent, the \
         plate is scrap the moment it leaves the machine.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bearer_warning_carries_both_halves() {
        // Assert on the BODY, not the rendered string: wrapping inserts line
        // breaks mid-phrase, so a rendered-text assertion tests the wrapper
        // rather than the content it is supposed to guard.
        let w = bearer_warning();
        let s = format!("{} {}", w.headline, w.body);
        assert!(s.contains("broadcast"), "must say what a holder CAN do");
        assert!(
            s.contains("WITNESS SHAPE") && s.contains("no script engine"),
            "must say the check is structural, not a proof"
        );
        assert!(
            s.contains("CAN defeat it"),
            "must say an exotic input can defeat the check"
        );
        assert!(
            !s.contains("cannot redirect"),
            "must not state an unqualified guarantee §8.6 does not deliver"
        );
    }

    /// The operator counts characters against this. A wrong span sends them to
    /// re-cut a string that is correct.
    #[test]
    fn correction_coverage_groups_equal_lengths() {
        let w = correction_coverage(&[90, 90, 90, 72]);
        assert!(w.body.contains("strings 1-3 are 90"), "got: {}", w.body);
        assert!(w.body.contains("string 4 is 72"), "got: {}", w.body);
        assert!(w.body.contains("all 4 strings are required"));
    }

    #[test]
    fn correction_coverage_handles_a_single_string() {
        let w = correction_coverage(&[87]);
        assert!(w.body.contains("string 1 is 87"), "got: {}", w.body);
    }

    #[test]
    fn steel_instruction_names_the_command() {
        assert!(
            verify_the_steel(Form::Strings)
                .to_string()
                .contains("mt verify <")
        );
    }

    /// **The two forms must not name each other's command.** `mt verify` reads
    /// `mt1` strings and `mt inspect` reads a transaction's bytes, so each is
    /// a check the other's operator cannot perform — and this is an
    /// instruction for an irreversible cut. Asserted BOTH WAYS: one direction
    /// alone passes if the function simply always says both.
    #[test]
    fn each_form_names_only_its_own_post_cut_check() {
        let strings = verify_the_steel(Form::Strings).to_string();
        let record = verify_the_steel(Form::RawRecord).to_string();
        assert!(strings.contains("mt verify <") && !strings.contains("mt inspect"));
        assert!(record.contains("mt inspect") && !record.contains("mt verify <"));
        assert!(
            record.contains("SCAN"),
            "a QR plate is read by scanning it: {record}"
        );
    }

    /// The legend's FORMAT line tells a stranger how to READ the plate, so it
    /// is the one line that cannot be shared between the forms.
    #[test]
    fn the_legend_format_line_follows_the_form() {
        let tx = sample_tx();
        let lock = crate::locktime::read(&tx);
        let strings = legend(&tx, &lock, None, None, None, 6, Form::Strings);
        let record = legend(&tx, &lock, None, None, None, 6, Form::RawRecord);
        assert!(strings.contains("FORMAT: mt1 - github.com/bg002h/mnemonic-transaction"));
        assert!(!record.contains("mt1 codex32"), "got: {record}");
        assert!(record.contains("raw transaction, QR"), "got: {record}");
        // The per-plate numbering is knowledge mt has only for the strings.
        assert!(strings.contains("1/6"), "got: {strings}");
        assert!(
            !record.contains("1/6"),
            "the device chooses the QR layout; mt must not invent a plate \
             count for steel: {record}"
        );
    }

    /// A transaction to hand `locktime::read`. Content is irrelevant here —
    /// only the legend's form-dependent lines are under test.
    fn sample_tx() -> bitcoin::Transaction {
        bitcoin::Transaction {
            version: bitcoin::transaction::Version::TWO,
            lock_time: bitcoin::absolute::LockTime::ZERO,
            input: vec![],
            output: vec![],
        }
    }
}
