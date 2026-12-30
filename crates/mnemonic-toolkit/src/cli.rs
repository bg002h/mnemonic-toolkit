//! `mnemonic` — engraving-bundle CLI for the m-format star.
//!
//! The CLI entry point (`run`) lives in the library, not in `main.rs`, so the
//! integration tests link the library instead of recompiling the binary.
//! `main.rs` is a one-line shim over [`run`].

use crate::error::ToolkitError;
use crate::{argv_guard, argv_shape, cmd, error, out_sink};
use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use std::io::{self, Write};
use std::process::ExitCode;

/// Top-level `after_help` footer (renders on both `mnemonic -h` and
/// `mnemonic --help`). Points users who hold the entropy but have lost the
/// BIP-39 passphrase at btcrecover: `mnemonic` cannot brute-force a
/// passphrase, because a BIP-39 passphrase has no internal verifier —
/// every candidate yields a valid-looking wallet, so correctness is only
/// definable against a known address/xpub/master-fingerprint, an
/// external-derivation-oracle attack outside this tool's scope. Date-stamped
/// per the 2026-05-25 recon decision; guarded by
/// `cli_help_fixtures::top_level_help_points_to_btcrecover_for_passphrase_recovery`
/// and mirrored in `docs/manual/src/40-cli-reference/41-mnemonic.md`.
///
/// The root `--help` footer: the passphrase pointer, then the
/// constellation exit-code legend (`SPEC_constellation_exit_codes.md` R11,
/// word for word; the text lives in `exit_code::HELP_LEGEND`). A `concat!` of
/// literals because clap's `after_help` takes a `&'static str` here.
const ROOT_AFTER_HELP: &str = concat!(
    "RECOVERING A FORGOTTEN BIP-39 PASSPHRASE:
  If you have your seed words (entropy) but not the BIP-39 passphrase
  (the optional \"25th word\"): if you have a LIST of likely passphrases,
  `mnemonic xpub-search passphrase-of-xpub --passphrase-candidates-file
  <file> --target-xpub <a known xpub>` tests each candidate against a
  value you already know. To GENERATE or mutate a keyspace (wordlists,
  masks, typo models), `mnemonic` does not — an external open-source tool
  does: btcrecover searches passphrase candidates and confirms each by
  deriving an address / xpub / master-fingerprint at common default paths
  and matching a value you already know.
    btcrecover (maintained):  https://github.com/3rdIteration/btcrecover
    original:                 https://github.com/gurnec/btcrecover
  Pointer current as of 2026-05-25. Run untrusted recovery tools
  offline, on an air-gapped machine.

",
    "Exit status: 0 = done, every check passed. 64 = bad command line, nothing
ran. 101 = internal error. 130 = stopped by the operator. Other codes from
128 up = killed by a signal. Otherwise the sum (1 to 63) of: 1 a check said
no; 2 an input is invalid; 4 verify the result before trusting it; 8 refused
(network mismatch, secret on the command line, unsafe output); 16 a
correction was applied; 32 a file, device or helper failed."
);

/// `mnemonic repair --help`'s bits line (`SPEC_constellation_exit_codes.md`
/// R11: once `mnemonic repair` takes `mt1`, "its line names 2, 4, 8, 16, 32
/// and 64"; design/SPEC_repair_move.md §4.2). The GUI reads this legend, so a
/// change here is a change to its contract.
pub(crate) const REPAIR_AFTER_HELP: &str = "Exit status: 0, 64 or 101, or the sum of: 2 an input \
is invalid; 4 verify the result before trusting it; 8 refused; 16 a correction was applied or a \
damaged copy needs re-cutting; 32 a file or device failed.";

/// The arguments whose VALUE is an input the verb works on, not a setting
/// (`SPEC_constellation_exit_codes.md` decision 2): when clap's value parser
/// rejects one of these, the run exits 2 (an input is invalid), not 64. "Who
/// checks the value does not change its class": a fingerprint typo is 2 in
/// every tool, and so is a malformed `--from`/`--slot` under
/// `--allow-argv-secret` (without it the argv guard answers first, 8).
const INPUT_VALUE_ARGS: &[&str] = &[
    "--address",
    "--cosigner",
    "--descriptor",
    "--descriptor-from",
    "--expect-fingerprint",
    "--expect-wallet-id",
    "--expect-xpub",
    "--fingerprint",
    "--from",
    "--master-fingerprint",
    "--md1",
    "--mk1",
    "--ms1",
    "--origin",
    "--origin-path",
    "--path",
    "--scheme",
    "--search-address",
    "--share",
    "--slot",
    "--target-address",
    "--target-xpub",
    "--xpub",
];

/// The exit code for a clap parse error: 0 for `--help`/`--version`, 2 for a
/// rejected value of an input argument ([`INPUT_VALUE_ARGS`]), 64 otherwise.
fn clap_error_exit_code(e: &clap::Error) -> u8 {
    use clap::error::{ContextKind, ContextValue, ErrorKind};
    if e.exit_code() == 0 {
        return crate::exit_code::OK;
    }
    if matches!(
        e.kind(),
        ErrorKind::InvalidValue | ErrorKind::ValueValidation
    ) {
        if let Some(ContextValue::String(arg)) = e.get(ContextKind::InvalidArg) {
            let name = arg.split([' ', '=']).next().unwrap_or("");
            if INPUT_VALUE_ARGS.contains(&name) {
                return crate::exit_code::INVALID;
            }
        }
    }
    crate::exit_code::USAGE
}

#[derive(Parser, Debug)]
#[command(
    name = "mnemonic",
    about = "engraving-bundle CLI for the m-format star (ms1 + mk1 + md1)",
    version,
    after_help = ROOT_AFTER_HELP
)]
pub(crate) struct Cli {
    /// v0.22.0 — skip auto-fire repair on decode failures; preserve
    /// pre-v0.22 exit policy. Global flag. Honored by `convert`,
    /// `inspect`, and (v0.22.1+) `verify-bundle`. For `verify-bundle`,
    /// auto-fire is additionally gated on `std::io::stdout().is_terminal()`
    /// to preserve the legacy VerifyCheck-row behavior when output is
    /// piped or captured (per v0.22.1 D18 — TTY-conditional default).
    /// Standalone `repair` ignores this flag (the whole point of that
    /// subcommand IS repair). Under `--json` calling contexts the
    /// auto-fire emits a structured JSON envelope on stdout (per v0.22.1
    /// D20) instead of text-form.
    #[arg(long, global = true)]
    no_auto_repair: bool,

    // NOTE the single-paragraph doc comment: clap-derive turns anything after a
    // blank line into `long_help`, and the mere PRESENCE of a long_help flips
    // `--help` from the compact layout to the verbose one for EVERY root option.
    // Measured: it rewrote 122 lines of `.examples-build/Examples.md`, none of
    // them about this flag. The rationale lives in `argv_guard`'s module docs.
    /// SPEC_constellation_cli_uniformity 6d — proceed even though secret material is on argv. Use it only where argv is safe (a single-user air-gapped box, an amnesic Tails session). The DECISION is not made here: `argv_guard::inspect` reads this flag out of raw `std::env::args()` before `Cli::try_parse()` runs; this declaration exists so clap ACCEPTS it and so `--help` and `gui-schema` show it. Greppable, so a reviewer can find every place a script opted in
    #[arg(long, global = true)]
    allow_argv_secret: bool,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// emit a 3-card engraving bundle from a phrase or xpub
    Bundle(cmd::bundle::BundleArgs),
    /// round-trip-check an engraved bundle
    VerifyBundle(cmd::verify_bundle::VerifyBundleArgs),
    /// convert between seed/key formats (BIP-39 / BIP-32 / WIF / ms1 / mk1)
    Convert(cmd::convert::ConvertArgs),
    /// list a wallet's receive/change addresses (batch, read-only)
    Addresses(cmd::addresses::AddressesArgs),
    /// decode a Bitcoin address → network(s) / script type / witness version / scriptPubKey
    DecodeAddress(cmd::decode_address::DecodeAddressArgs),
    /// emit watch-only wallet artifacts (Bitcoin Core importdescriptors, BIP-388 wallet_policy)
    ExportWallet(cmd::export_wallet::ExportWalletArgs),
    /// import a third-party wallet blob into an m-format bundle (BSMS, Bitcoin Core, Coldcard, descriptor, Electrum, Jade, Sparrow, Specter)
    ImportWallet(cmd::import_wallet::ImportWalletArgs),
    /// derive deterministic child entropy / keys from a master xprv (BIP-85)
    DeriveChild(cmd::derive_child::DeriveChildArgs),
    /// decrypt an Electrum field-encrypted secret (seed phrase / xprv) with a password
    ElectrumDecrypt(cmd::electrum_decrypt::ElectrumDecryptArgs),
    /// emit the set of BIP-39 last words that yield a valid checksum for an N-1 partial phrase
    FinalWord(cmd::final_word::FinalWordArgs),
    /// split a BIP-39 phrase into N XOR shares OR combine N shares back into a phrase
    SeedXor(cmd::seed_xor::SeedXorArgs),
    /// encode/decode SeedQR (BIP-39 mnemonic ↔ numeric digit-string QR payload)
    Seedqr(cmd::seedqr::SeedqrArgs),
    /// Wrap an existing nostr key (npub/nsec) as Bitcoin addresses/descriptors/WIF.
    Nostr(cmd::nostr::NostrArgs),
    /// Derive a BIP-352 silent-payment receiver address (base + labeled) from a seed.
    SilentPayment(cmd::silent_payment::SilentPaymentArgs),
    /// split a BIP-39 phrase or its entropy into SLIP-39 K-of-N shares (a Trezor opens another wallet with them) OR combine shares back
    Slip39(cmd::slip39::Slip39Args),
    /// split a secret into BIP-93 codex32 K-of-N (ms1) shares OR combine shares back
    MsShares(cmd::ms_shares::MsSharesArgs),
    /// emit roff man pages for the whole CLI tree into a directory (clap-faithful)
    GenMan(cmd::gen_man::GenManArgs),
    /// emit SPEC §7 GUI-overlay flag-surface schema JSON (companion to `mnemonic-gui` v0.2)
    GuiSchema(cmd::gui_schema::GuiSchemaArgs),
    /// BCH error-correct a corrupted m-format card (ms1 / mk1 / md1 / mt1)
    #[command(after_help = REPAIR_AFTER_HELP)]
    Repair(cmd::repair::RepairArgs),
    /// describe the contents of an m-format card (ms1 / mk1 / md1)
    Inspect(cmd::inspect::InspectArgs),
    /// compare wsh-vs-tr per-spending-condition cost for a miniscript or descriptor
    CompareCost(cmd::compare_cost::CompareCostArgs),
    /// search for a target (xpub, descriptor, address, or passphrase) under a seed or xpub
    XpubSearch(cmd::xpub_search::XpubSearchArgs),
    /// verify a Bitcoin message signature (legacy P2PKH signmessage + BIP-322 segwit/taproot)
    VerifyMessage(cmd::verify_message::VerifyMessageArgs),
    /// check a signing device's nonces against RFC 6979 / BIP 340 with a test seed and the PSBT it signed
    VerifyNonce(cmd::verify_nonce::VerifyNonceArgs),
    /// emit a watch-only restore document from a seed or --md1 (including single-sig templates); give --cosigner and seed inputs as needed
    Restore(cmd::restore::RestoreArgs),
    /// build a validated wsh(...) descriptor + BIP-388 policy from a JSON policy-tree spec
    BuildDescriptor(cmd::build_descriptor::BuildDescriptorArgs),
    /// encode an mk1/md1 card as an engravable BIP-39 Word Card (+ optional RAID), or --decode one back
    WordCard(cmd::word_card::WordCardArgs),
}

/// The `mnemonic` binary's `main`, called by the one-line `src/main.rs`.
#[doc(hidden)]
pub fn run() -> ExitCode {
    // v0.34.7 argv-hardening: no core dumps. It does NOT hide /proc/$PID/cmdline.
    mnemonic_toolkit::process_hardening::set_non_dumpable();

    // SPEC_constellation_cli_uniformity 6d, and THE ORDERING IS THE FIX: this
    // must decide before `Cli::try_parse()`. Measured on this binary, clap
    // echoes a stray positional verbatim -- `mnemonic convert --to xpub
    // --scheme bip84 "<a 12-word phrase>"` prints the whole phrase back at
    // exit 64 -- so a guard placed one line lower has already lost for any
    // shape clap has no declared flag to blame. Nothing below this point runs
    // when the guard refuses: no file is read, no environment variable is
    // resolved, and clap never sees argv.
    // F-687 fold 1 (review N1): `std::env::args()` PANICS (exit 101) on a
    // non-UTF-8 argument. Refuse it as a usage error instead, naming only the
    // position -- the bytes may be a secret, so they are never echoed.
    let argv: Vec<String> = match std::env::args_os()
        .enumerate()
        .map(|(i, a)| a.into_string().map_err(|_| i))
        .collect::<Result<Vec<String>, usize>>()
    {
        Ok(v) => v,
        Err(i) => {
            eprintln!(
                "error: argument {i} on argv (0 is `mnemonic` itself) is not valid UTF-8; \
                 refused (the value is not shown)"
            );
            return ExitCode::from(crate::exit_code::USAGE);
        }
    };
    crate::fd_ref::note_open(&argv);
    // The value-shape layer (design/SPEC_repair_move.md §2.1, §3.2): mt1, ms1
    // and transaction VALUES anywhere in argv are accepted with a warning,
    // held until the call's reader is known. It runs before the guard speaks,
    // so a guard refusal (8) follows the warnings' channel lines.
    let verdict = argv_guard::inspect(&argv);
    let intake = argv_shape::inspect(
        &argv,
        &Cli::command(),
        &argv_guard::value_positions(&argv),
        matches!(verdict, argv_guard::Verdict::Admitted),
        matches!(verdict, argv_guard::Verdict::Refuse(_)),
    );
    if let argv_guard::Verdict::Refuse(findings) = verdict {
        argv_shape::flush_warnings(false, false);
        let bearer = argv[1..].iter().any(|a| {
            matches!(
                mt_cli::argv::argv_carrier(mt_cli::argv::split_flag_value(a).1),
                Some(mt_cli::argv::Carrier::Mt1 | mt_cli::argv::Carrier::Transaction)
            )
        });
        let _ = writeln!(
            io::stderr(),
            "mnemonic: {}",
            argv_guard::refusal_message(&findings, bearer)
        );
        return ExitCode::from(argv_guard::EXIT_REFUSED);
    }

    // `Cli::try_parse()`, split so the network rule learns whether `--network`
    // was typed on the leaf subcommand (N2 `<run>`: "no --network given").
    let parsed = Cli::command()
        .try_get_matches_from(&intake.argv)
        .and_then(|mut m| {
            crate::network_rule::set_network_given(arg_typed(&m, "network"));
            let account_typed = arg_typed(&m, "account");
            let search_range_typed: Vec<&'static str> = [
                ("search_addr_min", "--search-addr-min"),
                ("search_addr_max", "--search-addr-max"),
                ("search_chain", "--search-chain"),
            ]
            .into_iter()
            .filter(|(id, _)| arg_typed(&m, id))
            .map(|(_, flag)| flag)
            .collect();
            let mut cli =
                Cli::from_arg_matches_mut(&mut m).map_err(|e| e.format(&mut Cli::command()))?;
            // Step 8a-0: restore refuses a typed `--account` beside `--origin`.
            if let Command::Restore(a) = &mut cli.command {
                a.account_given = account_typed;
                a.search_range_given = search_range_typed.clone();
            }
            if let Command::VerifyBundle(a) = &mut cli.command {
                a.account_given = account_typed;
                a.search_range_given = search_range_typed;
            }
            Ok(cli)
        });
    let cli = match parsed {
        Ok(c) => c,
        Err(e) => {
            // Exit-code spec decision 2: usage is 64 (clap's own 2 is the
            // INVALID bit here), except a rejected input VALUE, which is 2.
            let base = clap_error_exit_code(&e);
            if e.use_stderr() {
                // A clap error is a refusal before any read: every warning's
                // ending is "not taken" (§3.2 item 2).
                argv_shape::flush_warnings(false, true);
                // §3.2 item 3 (L1 review r1 I1): no clap error prints an
                // argument's value, on any verb. A usage error goes to stderr;
                // a failed stderr print stays ignored.
                match clap_error_text(&e, &argv) {
                    Some(text) => {
                        let _ = io::stderr().write_all(text.as_bytes());
                    }
                    None => {
                        e.print().ok();
                    }
                }
                return ExitCode::from(base);
            }
            // `--help` / `--version` on stdout: a failed write follows the T6 contract.
            let mut sink = out_sink::OutSink::stdout();
            sink.check_read_only();
            if sink.error().is_none() {
                if let Err(pe) = e.print().and_then(|()| io::stdout().flush()) {
                    sink.record(pe);
                }
            }
            return finish_exit(&sink, base);
        }
    };

    // `mnemonic repair --mt1` (§1): mt's own code, on the raw process streams,
    // with this binary's probe facts. The sink sees no write for this call and
    // the exit status is mt's, so it returns here.
    if let Command::Repair(args) = &cli.command {
        if args.mt1 {
            let code = cmd::repair::run_mt1(args, intake.mt1.as_ref(), &intake.scan);
            mnemonic_toolkit::mlock::report_at_exit();
            return ExitCode::from(code);
        }
    }

    // Every other verb: the warnings print before any other output, each
    // ending by whether the verb reads the token (`repair` flushes its own,
    // after the refusals judged before any read).
    if !matches!(&cli.command, Command::Repair(_)) {
        argv_shape::flush_warnings(true, true);
    }
    let stdin = &mut io::stdin();
    let mut sink = out_sink::OutSink::stdout();
    let stdout = &mut sink;
    let stderr = &mut io::stderr();

    let result: Result<u8, ToolkitError> = match &cli.command {
        Command::Bundle(args) => cmd::bundle::run(args, stdin, stdout, stderr),
        Command::VerifyBundle(args) => {
            cmd::verify_bundle::run(args, stdin, stdout, stderr, cli.no_auto_repair)
        }
        Command::Convert(args) => {
            cmd::convert::run(args, stdin, stdout, stderr, cli.no_auto_repair)
        }
        // Stop deriving once no more rows can be delivered, as dice does.
        Command::Addresses(args) => {
            match cmd::addresses::run(args, stdin, &mut stdout.streaming(), stderr) {
                Err(error::ToolkitError::Io(e)) if e.kind() == io::ErrorKind::BrokenPipe => {
                    crate::secret_advisory::emit_output_class_advisory(
                        crate::secret_advisory::OutputClass::WatchOnly,
                        stderr,
                    );
                    Ok(0)
                }
                other => other,
            }
        }
        Command::DecodeAddress(args) => cmd::decode_address::run(args, stdin, stdout, stderr),
        Command::ExportWallet(args) => cmd::export_wallet::run(args, stdout, stderr).map(|_| 0),
        Command::ImportWallet(args) => {
            cmd::import_wallet::run(args, stdin, stdout, stderr, cli.no_auto_repair)
        }
        Command::DeriveChild(args) if args.application == "dice" => {
            cmd::derive_child::run(args, stdin, &mut stdout.streaming(), stderr).map(|_| 0)
        }
        Command::DeriveChild(args) => {
            cmd::derive_child::run(args, stdin, stdout, stderr).map(|_| 0)
        }
        Command::ElectrumDecrypt(args) => cmd::electrum_decrypt::run(args, stdin, stdout, stderr),
        Command::FinalWord(args) => cmd::final_word::run(args, stdin, stdout, stderr),
        Command::SeedXor(args) => cmd::seed_xor::run(args, stdin, stdout, stderr),
        Command::Seedqr(args) => cmd::seedqr::run(args, stdin, stdout, stderr),
        Command::Nostr(args) => cmd::nostr::run(args, stdin, stdout, stderr),
        Command::SilentPayment(args) => cmd::silent_payment::run(args, stdin, stdout, stderr),
        Command::Slip39(args) => cmd::slip39::run(args, stdin, stdout, stderr),
        Command::MsShares(args) => cmd::ms_shares::run(args, stdin, stdout, stderr),
        Command::GenMan(args) => {
            // Pass the UNBUILT `Cli::command()` tree — NO pre-`.build()` (C-1).
            // generate_to builds internally after disable_help_subcommand(true),
            // so no `*-help*.1` shadow pages are emitted.
            let root = Cli::command();
            cmd::gen_man::run(args, root, stdout).map(|_| 0)
        }
        Command::GuiSchema(args) => {
            // Re-derive the clap `Command` tree via CommandFactory so the
            // schema reflects the canonical clap-derive surface (single
            // source of truth — no parallel hand-maintained schema).
            let root = Cli::command();
            cmd::gui_schema::run(args, &root, stdout).map(|_| 0)
        }
        Command::Repair(args) => cmd::repair::run(args, &intake.scan, stdin, stdout, stderr),
        Command::Inspect(args) => {
            cmd::inspect::run(args, stdin, stdout, stderr, cli.no_auto_repair)
        }
        Command::CompareCost(args) => {
            cmd::compare_cost::run(args, stdin, stdout, stderr).map(|_| 0)
        }
        Command::VerifyMessage(args) => cmd::verify_message::run(args, stdin, stdout, stderr),
        Command::VerifyNonce(args) => cmd::verify_nonce::run(args, stdin, stdout, stderr),
        Command::XpubSearch(args) => {
            cmd::xpub_search::run(args, stdin, stdout, stderr, cli.no_auto_repair)
        }
        Command::Restore(args) => {
            cmd::restore::run(args, stdin, stdout, stderr, cli.no_auto_repair)
        }
        Command::BuildDescriptor(args) => cmd::build_descriptor::run(args, stdin, stdout, stderr),
        Command::WordCard(args) => cmd::word_card::run(args, stdin, stdout, stderr),
    };

    // Brian's ruling of 2026-11-26: `bundle` (an origin the user did not supply)
    // and `restore` (an origin the user asserted) exit 4 (UNVERIFIED) WITH their
    // output. If that output never reached stdout, R8 adds 32 in `finish_exit`
    // (36), as for every other verb.
    // The verb's own error line first (RepairShortCircuit prints nothing here), then the
    // write-error line from `finish_exit`.
    let mut trailer: Vec<String> = Vec::new();
    let code = match result {
        Ok(code) => {
            // N12: TX-R, the last line of a test-network run that printed
            // secret material made from a seed, after every other line: it
            // prints after `finish_exit` (the write-error line and the mlock
            // summary), as the trailer below (review M3).
            if let Some(line) = crate::network_rule::take_tx_r() {
                trailer.push(line.text);
            }
            code
        }
        // R2 I1: short-circuit fires a clean repair report on stderr inside
        // the helper; do NOT also emit the ToolkitError Display impl (which
        // would tack on "error: " noise). The exit code is carried in the
        // variant itself.
        Err(error::ToolkitError::RepairShortCircuit { exit_code }) => exit_code,
        // The network rule: its lines print last on stderr (after
        // `report_at_exit`), then the N10 machine line.
        Err(error::ToolkitError::NetworkRule { lines }) => {
            trailer = crate::network_rule::refusal_trailer(&lines);
            crate::network_rule::EXIT_NETWORK_MISMATCH
        }
        Err(e) => {
            // A refusal before any read: the warnings' endings are "not taken".
            argv_shape::flush_warnings(false, true);
            // Emit error per SPEC §6.5 + §5.5.
            let line = argv_shape::without_typed_private_keys(&e.to_string());
            let _ = writeln!(io::stderr(), "{}", line);
            if let Some(note) = crate::repair::md1_version_note(&line) {
                let _ = writeln!(io::stderr(), "note: {note}");
            }
            // `ms-shares combine` says for each share which command repairs it.
            let given = |word: &str| std::env::args_os().any(|v| v == word);
            let combine = given("ms-shares") && given("combine");
            if let Some(note) = crate::repair::damaged_card_note(&line).filter(|_| !combine) {
                let _ = writeln!(io::stderr(), "note: {note}");
            }
            if matches!(e, error::ToolkitError::UnknownHrp { .. }) {
                argv_shape::print_remedy_once();
            }
            e.exit_code()
        }
    };
    // R6 (decision 5): a verb that used a checksum-corrected value adds 16;
    // the plate is damaged, so say so (mk-codec corrects silently).
    let code = if crate::repair::correction_used() && code < crate::exit_code::USAGE {
        let _ = writeln!(
            io::stderr(),
            "mnemonic: note: a damaged card was corrected by BCH error correction and the \
             corrected value was used (exit bit 16); the plate is damaged -- run \
             `mnemonic repair` on it and re-engrave it"
        );
        crate::repair::with_r6(code)
    } else {
        code
    };
    let exit = finish_output(&mut sink, code);
    for line in trailer {
        let _ = writeln!(io::stderr(), "{line}");
    }
    exit
}

/// Whether the argument `id` (`network`, `account`) was typed on the command
/// line of the leaf subcommand (a clap default does not count).
fn arg_typed(m: &clap::ArgMatches, id: &str) -> bool {
    let mut m = m;
    while let Some((_, sub)) = m.subcommand() {
        m = sub;
    }
    m.ids().any(|i| i.as_str() == id)
        && m.value_source(id) == Some(clap::parser::ValueSource::CommandLine)
}

/// Every subcommand name `mnemonic` defines (the purge surface's allowlist).
pub(crate) fn verb_names() -> Vec<String> {
    Cli::command()
        .get_subcommands()
        .map(|s| s.get_name().to_string())
        .collect()
}

/// Every verb name (at any depth) and every `--long` option name `mnemonic`
/// defines: the names a mistyped token may be echoed beside.
fn toolkit_names() -> Vec<String> {
    fn walk(c: &clap::Command, names: &mut Vec<String>) {
        for a in c.get_arguments() {
            if let Some(l) = a.get_long() {
                names.push(format!("--{l}"));
            }
        }
        for sub in c.get_subcommands() {
            names.push(sub.get_name().to_string());
            walk(sub, names);
        }
    }
    let mut names = Vec::new();
    walk(&Cli::command(), &mut names);
    names.sort();
    names.dedup();
    names
}

/// Levenshtein distance, by characters.
fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = (prev + usize::from(ca != *cb)).min(row[j] + 1).min(cur + 1);
            prev = cur;
        }
    }
    row[b.len()]
}

/// `design/SPEC_repair_move.md` §3.2 item 3: the toolkit's own text for a clap
/// error that carries an argument's value, or `None` for one clap may print
/// (`--help`, `--version`, and the kinds whose text names only `mnemonic`'s
/// own arguments). This is `mt`'s `cli::clap_error_text` rule (mt-cli
/// `ca92b7a`), with `mnemonic`'s names.
///
/// **Fails closed**: a kind not listed as safe is replaced. The argument is
/// named by its position in the RAW argv (before the override strips
/// anything) and its length, with the option it was given to. At 16 or more
/// characters the text adds §3.2 item 3's hint and the purge block naming
/// `mnemonic <verb>`. A mistyped option (`--` and at most 10 lowercase letters
/// and dashes, `-x`, or within two edits of one of `mnemonic`'s option or verb
/// names) is still named as clap names it; what clap adds from `mnemonic`'s
/// own definitions (possible values, suggestions) stays, and so does clap's
/// reason for a value under 16 characters.
fn clap_error_text(e: &clap::Error, argv: &[String]) -> Option<String> {
    use clap::error::{ContextKind, ContextValue, ErrorKind};
    let ctx = |k: ContextKind| match e.get(k) {
        Some(ContextValue::String(s)) => Some(s.as_str()),
        _ => None,
    };
    if matches!(
        e.kind(),
        ErrorKind::DisplayHelp
            | ErrorKind::DisplayVersion
            | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
            | ErrorKind::MissingRequiredArgument
            | ErrorKind::MissingSubcommand
            | ErrorKind::ArgumentConflict
    ) {
        return None;
    }
    let names = toolkit_names();
    // A mistyped option: `--` and lowercase letters and dashes with fewer
    // than 25 letters (mt's limit is 10; `mnemonic`'s options are longer, and
    // 24 letters cannot hold a 37-symbol elided chunk), `-x`, or a near name.
    let word = |t: &str| {
        let lower_dash = |s: &str| {
            s.chars().all(|c| c.is_ascii_lowercase() || c == '-')
                && s.chars().filter(char::is_ascii_lowercase).count() < 25
        };
        (t.len() > 2 && t.starts_with("--") && lower_dash(&t[2..]))
            || (t.len() == 2
                && t.starts_with('-')
                && t[1..].chars().all(|c| c.is_ascii_alphabetic()))
            || (t.len() <= 32 && names.iter().any(|n| edit_distance(n, t) <= 2))
    };
    let characters = |n: usize| format!("{n} character{}", if n == 1 { "" } else { "s" });
    let flag = ctx(ContextKind::InvalidArg);
    let long = flag
        .and_then(|f| f.split_whitespace().next())
        .filter(|f| f.starts_with("--"));
    let position = |t: &str| {
        let beside_flag = long.and_then(|l| {
            let joined = format!("{l}={t}");
            argv.iter()
                .enumerate()
                .skip(1)
                .find(|(i, a)| **a == joined || (a.as_str() == t && argv[i - 1] == l))
        });
        beside_flag
            .or_else(|| {
                argv.iter().enumerate().skip(1).find(|(_, a)| {
                    a.as_str() == t
                        || a.split_once('=')
                            .is_some_and(|(f, v)| f.starts_with('-') && v == t)
                })
            })
            .map(|(i, _)| i)
    };
    let named = |t: &str| {
        // An admitted placeholder (`@argv:<N>`, §3.2 item 6) stands for
        // argument N: name that one, by its own length (T1 review r1 M9).
        if let Some(i) = argv_shape::admitted_index(t).filter(|&i| i < argv.len()) {
            return format!("argument {i} ({})", characters(argv[i].chars().count()));
        }
        let n = characters(t.chars().count());
        match position(t) {
            Some(i) => format!("argument {i} ({n})"),
            None => format!("an argument ({n})"),
        }
    };
    let (line, token) = match e.kind() {
        ErrorKind::UnknownArgument => match ctx(ContextKind::InvalidArg) {
            Some(t)
                if word(t)
                    && !argv_guard::value_positions(argv)
                        .iter()
                        .any(|&i| argv[i] == t || argv[i].starts_with(&format!("{t}="))) =>
            {
                (format!("unexpected argument '{t}' found"), Some(t))
            }
            Some(t) => (format!("unexpected {} found", named(t)), Some(t)),
            None => ("unexpected argument found".to_string(), None),
        },
        ErrorKind::InvalidSubcommand => match ctx(ContextKind::InvalidSubcommand) {
            Some(t) if word(t) => (format!("unrecognized subcommand '{t}'"), Some(t)),
            Some(t) => (format!("unrecognized subcommand: {}", named(t)), Some(t)),
            None => ("unrecognized subcommand".to_string(), None),
        },
        _ => match ctx(ContextKind::InvalidValue) {
            Some("") => (
                match flag {
                    Some(f) => format!("a value is required for '{f}' but none was supplied"),
                    None => "a value is required but none was supplied".to_string(),
                },
                None,
            ),
            Some(t) => {
                let mut line = match flag {
                    Some(f) => format!("{} is not a value mnemonic accepts for '{f}'", named(t)),
                    None => format!("{} is not a value mnemonic accepts", named(t)),
                };
                if t.chars().count() < 16 {
                    if let Some(reason) = std::error::Error::source(e) {
                        line.push_str(&format!(": {reason}"));
                    }
                }
                (line, Some(t))
            }
            None => (
                match flag {
                    Some(f) => format!("the value given for '{f}' is not one mnemonic accepts"),
                    None => "the command line is not one mnemonic accepts".to_string(),
                },
                None,
            ),
        },
    };
    let mut text = format!("error: {line}\n");
    if let Some(ContextValue::Strings(v)) = e.get(ContextKind::ValidValue) {
        text.push_str(&format!("  [possible values: {}]\n", v.join(", ")));
    }
    let mut tips: Vec<String> = Vec::new();
    match e.get(ContextKind::SuggestedArg) {
        Some(ContextValue::String(s)) => tips.push(format!("a similar argument exists: '{s}'")),
        Some(ContextValue::Strings(v)) if !v.is_empty() => {
            tips.push(format!("a similar argument exists: '{}'", v.join("', '")));
        }
        _ => {}
    }
    match e.get(ContextKind::SuggestedSubcommand) {
        Some(ContextValue::String(s)) => tips.push(format!("a similar subcommand exists: '{s}'")),
        Some(ContextValue::Strings(v)) if !v.is_empty() => {
            tips.push(format!(
                "some similar subcommands exist: '{}'",
                v.join("', '")
            ));
        }
        _ => {}
    }
    if let Some(ContextValue::String(s)) = e.get(ContextKind::SuggestedValue) {
        tips.push(format!("a similar value exists: '{s}'"));
    }
    if !tips.is_empty() {
        text.push('\n');
        for t in tips {
            text.push_str(&format!("  tip: {t}\n"));
        }
    }
    if token.is_some_and(|t| !word(t) && t.chars().count() >= 16) {
        text.push_str("\n  mnemonic does not print the argument back.\n  hint: ");
        text.push_str(argv_shape::ELIDED_HINT);
        text.push_str(".\n");
        // One purge block per call: the warnings' flush may have printed it.
        if !argv_shape::purge_printed() {
            text.push('\n');
            text.push_str(&argv_shape::purge_block(
                &argv_shape::purge_surface(argv, &Cli::command()),
                true,
            ));
        }
    }
    text.push_str("\nFor more information, try '--help'.\n");
    Some(text)
}

// Ordinary command output can still have a buffered partial line.
fn finish_output<W: Write>(sink: &mut out_sink::OutSink<W>, code: u8) -> ExitCode {
    let _ = sink.flush();
    finish_exit(sink, code)
}

/// Map the exit code once (T6): a recorded stdout write error prints
/// `mnemonic: cannot write the output: <error>` on stderr and ADDS 32 to the
/// code (exit-code spec R8); 64 and 101 are kept.
fn finish_exit<W: Write>(sink: &out_sink::OutSink<W>, code: u8) -> ExitCode {
    if let Some(err) = sink.error() {
        let _ = writeln!(io::stderr(), "mnemonic: cannot write the output: {err}");
    }
    let exit = ExitCode::from(sink.exit_code(code));

    // Cycle B SPEC §2 row 3 + §6 G2.5 — emit a 2-line stderr summary iff
    // any pin_pages_for call soft-failed during this invocation. No-op
    // when failure_count == 0. Runs on both Ok and Err paths.
    mnemonic_toolkit::mlock::report_at_exit();

    exit
}

#[cfg(test)]
mod tests {
    #[test]
    fn final_partial_line_flush_failure_adds_io_exit_bit() {
        use super::*;
        struct Partial;
        impl Write for Partial {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                Ok(bytes.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Err(io::Error::other("final flush probe"))
            }
        }
        let mut sink = out_sink::OutSink::new(Partial);
        sink.write_all(b"no newline").unwrap();
        assert!(sink.error().is_none());
        assert_eq!(finish_output(&mut sink, 1), ExitCode::from(33));
        assert!(sink.error().is_some());
    }

    /// R11: the root `--help` ends with the spec's legend, word for word.
    #[test]
    fn root_help_ends_with_the_exit_code_legend() {
        // Final review N2: compared with whitespace normalised, so the legend
        // may be wrapped or joined to one line without failing this test.
        let norm = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(norm(super::ROOT_AFTER_HELP).ends_with(&norm(crate::exit_code::HELP_LEGEND)));
        assert!(super::ROOT_AFTER_HELP.starts_with("RECOVERING A FORGOTTEN BIP-39 PASSPHRASE:"));
    }

    /// design/SPEC_repair_move.md §2.1 "Finding positionals before clap": the
    /// pre-clap scan finds exactly the positionals clap's `get_many` returns,
    /// on the §7 item 2 and 2a argv shapes (public test strings only).
    #[test]
    fn scan_agrees_with_clap_on_the_repair_rows() {
        use clap::CommandFactory;
        let mk1 =
            "mk1pppv6epp0f30mtxzd65mvwcur9usdatwuqvq6z70r9nwrgk6xn6l8gy6nv9ntxxnk03cwradr3dwn";
        let rows: Vec<Vec<&str>> = vec![
            vec!["repair", "--mt1"],
            vec!["repair", "--mt1", "-"],
            vec!["repair", "--mt1", "--in", "f.txt"],
            vec![
                "repair",
                "--mt1",
                "--group-size",
                "5",
                "--separator",
                " ",
                "-",
            ],
            vec![
                "repair",
                "--mt1",
                "--elide-prefix",
                "--out",
                "o",
                "--allow-world-readable",
            ],
            vec!["repair", "--ms1", "--in", "f.txt"],
            vec!["repair", "--ms1", "-", "x", "y"],
            vec!["repair", "--ms1=-", "x"],
            vec!["repair", "--mk1", mk1, "--max-indel", "1", "x"],
            vec!["repair", "--md1", "-", "--mk1", "-", "x", "--", "--json"],
            vec!["repair", "--json", mk1, "-"],
            vec!["inspect", "--mk1", mk1, "x", "y"],
            vec!["inspect", "x", "--md1", "a", "b"],
            vec![
                "verify-bundle",
                "--network",
                "mainnet",
                "--md1",
                "a",
                "--mk1",
                "b",
                "x",
            ],
            vec!["--allow-argv-secret", "repair", "x", "--no-auto-repair"],
        ];
        for row in rows {
            let mut argv = vec!["mnemonic".to_string()];
            argv.extend(row.iter().map(|s| s.to_string()));
            let root = super::Cli::command();
            let scan = crate::argv_shape::scan(&argv, &root);
            let found: Vec<&str> = scan
                .positionals()
                .iter()
                .map(|&i| argv[i].as_str())
                .collect();
            let m = root
                .clone()
                .try_get_matches_from(&argv)
                .unwrap_or_else(|e| panic!("{row:?}: {e}"));
            let (_, sub) = m.subcommand().unwrap();
            let clap: Vec<&str> = sub
                .get_many::<String>("extra_strings")
                .map(|v| v.map(String::as_str).collect())
                .unwrap_or_default();
            assert_eq!(found, clap, "{row:?}");
        }
    }
}
