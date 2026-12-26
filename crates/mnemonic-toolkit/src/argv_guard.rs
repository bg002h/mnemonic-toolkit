//! **THE PRE-PARSER argv GUARD** — `SPEC_constellation_cli_uniformity` §6d,
//! P3 rows 14 and 15.
//!
//! Secret material handed to `mnemonic` on the command line is refused
//! **before `Cli::try_parse()` sees any of it**, and `--allow-argv-secret`
//! proceeds.
//!
//! # Why the ordering is normative and not an implementation note
//!
//! §6d rules it so, and the reason is reproducible in this binary today.
//! `mt`'s own source records the lesson from the other side: when its check
//! lived inside the `encode` subcommand, clap rejected the unexpected
//! positional first — **and clap's error echoed the entire bearer transaction
//! to stderr.** A guard downstream of the parser has already lost.
//!
//! **Measured here, on this binary, before this module existed** (the point is
//! that it was run, not assumed):
//!
//! ```text
//! $ mnemonic convert --from phrase=<12 words> --to xpub --scheme bip84 --bogus-flag
//! error: unexpected argument '--bogus-flag' found          <- names the FLAG
//! $ mnemonic convert --to xpub --scheme bip84 "<the 12 words>"
//! error: unexpected argument 'abandon abandon … about' found   <- echoes the PHRASE
//! ```
//!
//! So clap does **not** echo a declared flag's *value* on an unrelated error,
//! and it **does** echo a stray *positional* verbatim, at exit 64. That
//! measurement decides two things this module would otherwise have had to
//! guess at:
//!
//! - The override does **not** need to strip the admitted token out of the argv
//!   handed to clap. `mnemonic`'s material is flag-borne, and a flag's value is
//!   never echoed. (`--allow-argv-secret` is additionally a real, global clap
//!   flag, so clap accepts it rather than erroring on it.)
//! - The stray-positional echo is a **live, pre-existing leak** in a shape this
//!   row's flag-keyed table cannot reach. It is filed, not papered over — see
//!   the P3 log's follow-ups.
//!
//! # It does not invent a recogniser
//!
//! §7 of the spec rules that `mnemonic` **conforms rather than invents**: the
//! toolkit already ships an argv-secret subsystem, and P3 keys the refusal off
//! it instead of building a second one that could drift. So the `<node>=` half
//! of the table below tests its token against
//! [`mnemonic_toolkit::secret_taxonomy::SECRET_NODE_TYPES_ARGV`] — the same
//! `pub const &[&str]` that `NodeType::is_argv_secret_bearing` is held in
//! lockstep with by a parity test — and the `--slot @N.<subkey>=` half tests
//! against [`mnemonic_toolkit::secret_taxonomy::SECRET_SLOT_SUBKEYS`]. **Neither list is
//! copied here.** A tenth node type added to that const is refused by this
//! guard the moment it lands, and `argv_parity_covers_every_secret_node_type`
//! in `tests/cli_p3_argv_refusal.rs` is generated from the const so it cannot
//! silently fall behind.
//!
//! Matching a flag NAME in raw argv is a string comparison, not a parse, which
//! is what makes §6d's ordering achievable at all.
//!
//! # What this row does NOT reach, and why — stated rather than hidden
//!
//! One of the eleven argv-material shapes the toolkit ships is **deliberately
//! outside** the table, because refusing it would advise a channel that does
//! not exist — the one thing §6h forbids outright:
//!
//! - **A positional `ms1`** (`inspect`, `repair`). Catching material that no
//!   flag declares is §6d's *second*, value-shape layer; this row's work is the
//!   first, flag-keyed layer. The shape is also exactly what clap echoes, per
//!   the measurement above (F-352).
//!
//! `--share` (`ms-shares combine`, `slip39 combine`, `seed-xor combine`) and
//! `--ms1` on `verify-bundle` / `import-wallet` WERE in this list (F-351,
//! F-353) and are now refused (F-688): `--share -` reads one share and
//! `--share @env:VAR` supplies each further one, `verify-bundle --ms1 -`
//! reads one card (F-689), and `--ms1 @env:VAR` resolves on both verbs.
//!
//! All are filed with owning phases rather than left to be rediscovered.

use mnemonic_toolkit::secret_taxonomy::{SECRET_NODE_TYPES_ARGV, SECRET_SLOT_SUBKEYS};

/// The override, spelled as `me sysw pack` and `mt` spell it. §6d declines to
/// rename it: the predicate is deliberately the union of secret and bearer, and
/// at argv they are the same problem.
pub const OVERRIDE_FLAG: &str = "--allow-argv-secret";

/// Exit code for the refusal.
///
/// **8, REFUSED** (`SPEC_constellation_exit_codes.md` §3 test 1's exception
/// and R2): a secret on argv is declined under a safety rule that a channel
/// (stdin, `@env:`) or `--allow-argv-secret` would waive. The guard runs
/// before clap, so a secret on argv plus a bad flag is 8, not 64.
pub const EXIT_REFUSED: u8 = crate::exit_code::REFUSED;

/// The flags whose VALUE is secret material, with the private channel that
/// exists for each.
///
/// `Channel::Stdin` names a companion flag; `Channel::Sentinel` names the `-`
/// value form. Which one is right per flag was measured against the binary's
/// own `gui-schema`, not assumed: `--passphrase-stdin` exists on every
/// subcommand that declares `--passphrase`, and `--ms1-stdin` exists **only**
/// on the three `xpub-search` verbs — where `--ms1 -` in turn does *not* work
/// (it is taken as a literal one-character `ms1` string, measured at exit 1).
/// That asymmetry is why [`channel_for`] takes the argv.
#[derive(Clone, Copy)]
enum Shape {
    /// `--from <node>=<material>`; refuse iff `<node>` is argv-secret-bearing.
    NodeEquals,
    /// `--slot @N.<subkey>=<material>`; refuse iff `<subkey>` is secret-bearing.
    SlotEquals,
    /// The whole value is the material. `sentinel` says whether `-` is a real
    /// stdin channel for this flag (and therefore exempt) or just a
    /// one-character value.
    Whole { class: &'static str, sentinel: bool },
    /// `--share`: `seed-xor combine` takes `<node>=<material>` (like `--from`);
    /// `ms-shares combine` and `slip39 combine` take the whole value. Which one
    /// is decided by the subcommand word.
    Share,
}

struct Entry {
    flag: &'static str,
    shape: Shape,
}

/// The table. Ten of the eleven argv-material shapes the toolkit ships; the
/// omission is named in this module's header with its reason.
const TABLE: &[Entry] = &[
    Entry {
        flag: "--from",
        shape: Shape::NodeEquals,
    },
    Entry {
        flag: "--slot",
        shape: Shape::SlotEquals,
    },
    Entry {
        flag: "--passphrase",
        // F-687: `--passphrase -` reads stdin on every subcommand.
        shape: Shape::Whole {
            class: "a BIP-39 passphrase",
            sentinel: true,
        },
    },
    Entry {
        flag: "--bip38-passphrase",
        shape: Shape::Whole {
            class: "a BIP-38 passphrase",
            // F-687b: `-` reads stdin, like `--passphrase -`.
            sentinel: true,
        },
    },
    Entry {
        flag: "--decrypt-password",
        shape: Shape::Whole {
            class: "a wallet decryption password",
            // F-687b: `-` reads stdin, like `--passphrase -`.
            sentinel: true,
        },
    },
    Entry {
        flag: "--phrase",
        shape: Shape::Whole {
            class: "a BIP-39 phrase",
            sentinel: false,
        },
    },
    Entry {
        flag: "--secret",
        shape: Shape::Whole {
            class: "private key material",
            sentinel: false,
        },
    },
    Entry {
        flag: "--digits",
        shape: Shape::Whole {
            class: "a SeedQR digit string",
            sentinel: true,
        },
    },
    Entry {
        flag: "--ms1",
        shape: Shape::Whole {
            class: "a codex32 (ms1) card -- seed-equivalent",
            sentinel: true,
        },
    },
    // F-688 / F-351: the per-record private channel is `@env:VAR` (one per
    // share, resolved by every `combine` verb) plus a single `-`.
    Entry {
        flag: "--share",
        shape: Shape::Share,
    },
];

/// The human-readable class of a `<node>=` / `@N.<subkey>=` token.
fn class_of_token(token: &str) -> &'static str {
    match token {
        "phrase" => "a BIP-39 phrase",
        "entropy" => "raw seed entropy",
        "xprv" => "a BIP-32 extended PRIVATE key",
        "wif" => "a WIF private key",
        "ms1" => "a codex32 (ms1) card -- seed-equivalent",
        "bip38" => "a BIP-38 encrypted private key",
        "electrum-phrase" => "an Electrum seed phrase",
        "seedqr" => "a SeedQR digit string",
        "minikey" => "a Casascius mini private key",
        _ => "secret key material",
    }
}

/// One refused occurrence. The value is **never** carried in it — only its
/// class and where it sat (never its length, pp-s2-2).
pub struct Finding {
    /// The flag as the operator wrote it, e.g. `--from phrase=`.
    pub flag: String,
    pub class: &'static str,
    /// The private channel that exists for this flag on this invocation.
    pub channel: String,
    /// Index in argv. argv[0] is the binary itself.
    pub position: usize,
    /// E6: the last argv index of an unquoted-phrase window that starts at
    /// `position`; `None` for a single argument.
    pub through: Option<usize>,
}

/// The subcommand word — the first token at `argv[1..]` that does not begin
/// with `-`.
///
/// **THE LITERAL READ IS SAFE HERE, AND THE REASON IS SPECIFIC RATHER THAN
/// GENERAL.** `me`'s equivalent had to reject exactly this shape, because a
/// flag VALUE that followed a `-`-prefixed token could pose as the surface and
/// grant an override. `mnemonic` has **two** root-level global flags —
/// `--no-auto-repair` and `--allow-argv-secret` — and **both are booleans**, so
/// nothing that precedes the subcommand consumes a value, and no value can
/// stand where this function looks. `subcommand_word_survives_a_global_flag`
/// pins that; if a root-level global ever takes a value, this becomes
/// spoofable and must move to an allowlist.
fn subcommand_word(argv: &[String]) -> Option<&str> {
    argv.iter()
        .skip(1)
        .map(String::as_str)
        .find(|t| !t.starts_with('-'))
}

/// The private channel for a (subcommand, flag) pair — or `None` where the tool
/// has none.
///
/// **`None` MEANS "DO NOT REFUSE HERE", AND THAT IS §6h RATHER THAN A GAP IN
/// NERVE.** *"The remedy must not forward-reference a channel that does not
/// exist"* is the rule this file is most exposed to, and a refusal whose remedy
/// cannot be followed is worse than the advisory it replaced: it stops the
/// operator without telling them what to do instead. The remaining `None`s
/// were **measured on the binary**. (`--slot` on `export-wallet` is no longer
/// one of them: it names the watch-only form, T7.)
fn channel_for(
    flag: &str,
    sub: Option<&str>,
    subkey_form: Option<&str>,
    argv: &[String],
) -> Option<String> {
    match (flag, sub) {
        // Measured: `--ms1 -` reads stdin on `inspect` and `repair`;
        // `--ms1-stdin` exists ONLY on the three `xpub-search` verbs, where
        // `--ms1 -` is instead taken as a literal one-character ms1 string;
        // neither exists on `verify-bundle` or `import-wallet`.
        ("--ms1", Some("inspect" | "repair")) => Some("--ms1 -".into()),
        ("--ms1", Some("xpub-search")) => Some("--ms1-stdin".into()),
        // F-353 (resolved): `verify-bundle --ms1 -` reads one card from stdin
        // (F-689) and both verbs resolve `--ms1 @env:VAR`.
        ("--ms1", Some("verify-bundle")) => {
            Some("--ms1 -   (stdin, one card; or --ms1 @env:VAR)".into())
        }
        ("--ms1", Some("import-wallet")) => Some("--ms1 @env:VAR".into()),
        ("--ms1", _) => None,
        // F-351 / F-688 (resolved): `-` reads ONE share, `@env:VAR` is the
        // per-record channel, so a K-of-N recovery is `--share -` once plus
        // `--share @env:VAR` for each further share (measured: stdin + env
        // combine recovers the phrase).
        ("--share", Some("seed-xor")) => Some(share_channel_seed_xor(
            subkey_form.map(|k| k.trim_end_matches('=')),
        )),
        ("--share", _) => {
            Some("--share -   (stdin, one share; or --share @env:VAR, once per share)".into())
        }
        // Measured: `--slot @N.<subkey>=-` reads stdin on `bundle` and
        // `verify-bundle`; on `import-wallet` the `-` is taken literally and
        // the channel is the `@env:` sentinel, which its own shipped advisory
        // already names and which resolves (measured).
        ("--slot", Some("import-wallet")) => Some(format!(
            "--slot {}@env:VAR",
            subkey_form.unwrap_or("@N.phrase=")
        )),
        // architect-secret-mn-decisions-1124 T7: a bare, typo'd or secret
        // `--slot` value reaches clap's echo, so it is refused with this text.
        ("--slot", Some("export-wallet")) => Some(
            "--slot @N.xpub=<xpub>   (export-wallet is watch-only; a secret goes to mnemonic bundle)"
                .into(),
        ),
        ("--slot", _) => Some(format!("--slot {}-", subkey_form.unwrap_or("@N.phrase="))),
        ("--from", _) => Some(from_channel(
            &verb_words(argv),
            subkey_form.map(|k| k.trim_end_matches('=')),
        )),
        ("--digits", _) => Some("--digits -".into()),
        // F-687: all three private `--passphrase` channels exist on every
        // subcommand that declares the flag (fold 1, review N3).
        ("--passphrase", _) => {
            Some("--passphrase -   (stdin; or --passphrase-stdin, or --passphrase @env:VAR)".into())
        }
        // F-687b: the same three channels.
        ("--bip38-passphrase", _) => Some(
            "--bip38-passphrase -   (stdin; or --bip38-passphrase-stdin, or --bip38-passphrase @env:VAR)"
                .into(),
        ),
        ("--decrypt-password", _) => Some(
            "--decrypt-password -   (stdin; or --decrypt-password-stdin, or --decrypt-password @env:VAR)"
                .into(),
        ),
        (other, _) => Some(format!("{other}-stdin")),
    }
}

/// The secret forms each verb's own `--from` reads, in printed order (FIX
/// `FIX_tk_seedxor_argv_channel.md` §2b item 2). The key is the verb words `V`
/// (see [`verb_words`]). `convert` is not here: it reads every form, so its
/// channel is the typed token itself. `word-card` is not here either: its
/// `--from` takes a public mk1/md1 card, so it has no secret form. Any other
/// `V` (a surface with no `--from`, or the bare `mnemonic`) has none.
const FORMS: &[(&str, &[&str])] = &[
    ("seed-xor split", &["phrase", "entropy", "ms1", "seedqr"]),
    ("final-word", &["phrase"]),
    ("seedqr encode", &["phrase", "entropy", "ms1", "seedqr"]),
    ("seedqr decode", &["seedqr"]),
    ("ms-shares split", &["phrase", "entropy", "ms1", "seedqr"]),
    ("slip39 split", &["phrase", "entropy", "ms1", "seedqr"]),
    (
        "derive-child",
        &["phrase", "entropy", "ms1", "seedqr", "xprv"],
    ),
    (
        "addresses",
        &["phrase", "entropy", "seedqr", "electrum-phrase", "xpub"],
    ),
    ("restore", &["phrase", "entropy", "ms1", "seedqr"]),
    ("verify-bundle", &["phrase", "entropy", "ms1", "seedqr"]),
    ("verify-nonce", &["phrase", "entropy", "ms1", "seedqr"]),
    (
        "xpub-search address-of-seed",
        &["phrase", "entropy", "ms1", "seedqr"],
    ),
];

/// The verb words `V`, taken from the clap command tree and never from a typed
/// token: the first non-dash token if it is a subcommand name; for a group
/// (a subcommand that has subcommands) plus the next non-dash token if it is a
/// child name; otherwise empty. (Building `V` from raw tokens would print a
/// pasted value in the channel: `mnemonic --from phrase=<words>`.)
fn verb_words(argv: &[String]) -> String {
    use clap::CommandFactory;
    let root = crate::cli::Cli::command();
    let mut rest = argv
        .iter()
        .skip(1)
        .map(String::as_str)
        .filter(|t| !t.starts_with('-'));
    let Some(first) = rest.next() else {
        return String::new();
    };
    let Some(sub) = root.get_subcommands().find(|c| c.get_name() == first) else {
        return String::new();
    };
    if sub.has_subcommands() {
        if let Some(next) = rest.next() {
            if let Some(child) = sub.get_subcommands().find(|c| c.get_name() == next) {
                return format!("{} {}", sub.get_name(), child.get_name());
            }
        }
    }
    sub.get_name().to_string()
}

fn forms_of(v: &str) -> Option<&'static [&'static str]> {
    FORMS.iter().find(|(k, _)| *k == v).map(|(_, f)| *f)
}

/// ``phrase= only`` / ``phrase= or entropy=`` / ``phrase=, entropy= or seedqr=``.
fn forms_list(forms: &[&str]) -> String {
    match forms {
        [one] => format!("{one}= only"),
        [a, b] => format!("{a}= or {b}="),
        [init @ .., last] => {
            let head: Vec<String> = init.iter().map(|f| format!("{f}=")).collect();
            format!("{} or {last}=", head.join(", "))
        }
        [] => String::new(),
    }
}

/// `; mnemonic convert --from t=- --to phrase prints one`, only where it is
/// true and runs (architect M1): the token is a form `convert` turns into the
/// same seed's phrase.
fn convert_hint(t: &str) -> String {
    if matches!(t, "entropy" | "ms1" | "seedqr") {
        format!("; mnemonic convert --from {t}=- --to phrase prints one")
    } else {
        String::new()
    }
}

/// The `--from` channel for the verb words `v` and the typed token `t` (`None`
/// for a shapeless value). FIX §2b item 3.
fn from_channel(v: &str, t: Option<&str>) -> String {
    if v == "convert" {
        return format!(
            "--from {}-",
            t.map_or("phrase=".to_string(), |t| format!("{t}="))
        );
    }
    let Some(forms) = forms_of(v) else {
        return if v.is_empty() {
            "none on `mnemonic`; see `mnemonic --help`".to_string()
        } else {
            format!("none on `mnemonic {v}`; see `mnemonic {v} --help`")
        };
    };
    let first = forms[0];
    match t {
        None => format!("--from {first}=-"),
        Some(t) if forms.contains(&t) => format!("--from {t}=-"),
        Some(t) => {
            let hint = if first == "phrase" && v != "final-word" {
                convert_hint(t)
            } else {
                String::new()
            };
            format!(
                "--from {first}=-   ({v} reads {}, not {t}={hint})",
                forms_list(forms)
            )
        }
    }
}

/// The `seed-xor combine --share` channel: seed-xor reads only `phrase=`, so
/// the line is always the `phrase=` one; a typed token other than `phrase` adds
/// the clause naming what it reads (and, for entropy/ms1/seedqr, the convert
/// hint). FIX §2a.
fn share_channel_seed_xor(t: Option<&str>) -> String {
    let base = "--share phrase=-   (stdin, one share; or --share phrase=@env:VAR, once per share";
    match t {
        None | Some("phrase") => format!("{base})"),
        Some(t) => format!(
            "{base}; seed-xor combine reads phrase= only, not {t}={})",
            convert_hint(t)
        ),
    }
}

/// Is this value one of the tool's EXISTING private channels? Those are exempt
/// — refusing them would remove the very remedy the refusal points at.
fn is_private_channel_value(value: &str, sentinel_ok: bool) -> bool {
    value.is_empty() || value.starts_with("@env:") || (sentinel_ok && value == "-")
}

/// Split `--flag=value` into its halves, or `None` for a bare `--flag`.
fn inline_value<'a>(token: &'a str, flag: &str) -> Option<&'a str> {
    token
        .strip_prefix(flag)
        .and_then(|rest| rest.strip_prefix('='))
}

/// The verdict for one argv.
pub enum Verdict {
    /// Nothing secret on argv.
    Clean,
    /// Secret material on argv, and `--allow-argv-secret` was supplied.
    Admitted,
    /// Secret material on argv, with no override.
    Refuse(Vec<Finding>),
}

/// Scan raw argv. **Pure** — reads no file, resolves no environment variable,
/// and never sees a parser.
pub fn inspect(argv: &[String]) -> Verdict {
    let mut findings = Vec::new();
    // Tokens consumed as a flag's VALUE cannot also be read as the override.
    // Without this, `mnemonic convert --passphrase --allow-argv-secret` would
    // grant the override with the flag's own value — the value-spoofs-the-
    // surface defect `me` reproduced from the other direction.
    let mut consumed_as_value = vec![false; argv.len()];

    let mut i = 1;
    while i < argv.len() {
        let token = &argv[i];
        let mut matched = None;
        for e in TABLE {
            if let Some(v) = inline_value(token, e.flag) {
                matched = Some((e, v.to_string()));
                break;
            }
            if token == e.flag {
                if let Some(v) = argv
                    .get(i + 1)
                    .filter(|v| !ms1_without_value(e.flag, v, argv))
                {
                    consumed_as_value[i + 1] = true;
                    matched = Some((e, v.clone()));
                }
                break;
            }
        }
        if let Some((entry, value)) = matched {
            if let Some(f) = classify(entry, &value, argv, i) {
                findings.push(f);
            }
        }
        i += 1;
    }

    // E6 (architect-secret-mn-decisions-1124; architect-secmn-stops-tk-1206 R4):
    // an unquoted phrase is twelve or more single-word tokens.
    if let Some((first, last)) = phrase_window(argv) {
        findings.push(Finding {
            flag: "unquoted".to_string(),
            class: class_of_token("phrase"),
            channel: window_channel(argv),
            position: first,
            through: Some(last),
        });
    }

    // architect-secmn-stops-tk-1206 R3: a passphrase-class remedy offers stdin
    // only when stdin is free: no other argument reads it, and no other
    // finding's remedy needs it.
    let stdin_taken = argv
        .iter()
        .skip(1)
        .any(|t| t == "-" || t.ends_with("=-") || (t.starts_with("--") && t.ends_with("-stdin")));
    let remedies_needing_stdin = findings
        .iter()
        .filter(|f| {
            !f.channel.contains("@env:VAR")
                || PASSPHRASE_CLASS.contains(&f.flag.as_str())
                || f.channel.contains("=-")
                || f.channel.contains(" - ")
        })
        .count();
    if stdin_taken || remedies_needing_stdin > 1 {
        for f in findings.iter_mut() {
            if PASSPHRASE_CLASS.contains(&f.flag.as_str()) {
                f.channel = format!(
                    "{} @env:VAR   (stdin is needed elsewhere on this command line; \
                     a single stdin cannot serve both)",
                    f.flag
                );
            }
        }
    }

    if findings.is_empty() {
        return Verdict::Clean;
    }
    let overridden = argv
        .iter()
        .enumerate()
        .any(|(i, t)| t == OVERRIDE_FLAG && !consumed_as_value[i]);
    if overridden {
        Verdict::Admitted
    } else {
        Verdict::Refuse(findings)
    }
}

/// E6: the private channel for an unquoted phrase. `bundle` and
/// `import-wallet` read a phrase through `--slot @N.phrase=`, not `--from`.
pub(crate) fn window_channel(argv: &[String]) -> String {
    let v = verb_words(argv);
    match v.as_str() {
        "bundle" | "import-wallet" => channel_for("--slot", Some(&v), None, argv),
        _ => None,
    }
    .unwrap_or_else(|| from_channel(&v, Some("phrase")))
}

/// The flags whose remedy lists stdin first, then `@env:VAR` (`channel_for`).
const PASSPHRASE_CLASS: [&str; 3] = ["--passphrase", "--bip38-passphrase", "--decrypt-password"];

/// The shortest run of single-word argv tokens read as an unquoted phrase.
pub(crate) const PHRASE_RUN: usize = 12;

/// E6: the first run (lowest start) of [`PHRASE_RUN`] or more consecutive
/// tokens after argv[0] that are each a word of ONE shipped BIP-39 list,
/// trimmed and lowercased; its first and last argv positions. A window, never
/// a single word, so `bundle` and `help` stand. `word-card` is exempt: its
/// `--decode <WORD>...` takes Word-Card words, English BIP-39 words that
/// carry public mk1/md1 material (word_card.rs module doc).
fn phrase_window(argv: &[String]) -> Option<(usize, usize)> {
    if subcommand_word(argv) == Some("word-card") {
        return None;
    }
    // The verb word(s) never count (`bundle`, `repair`, `split` are BIP-39
    // words): a run may start at argv[1] only when that token is not a verb.
    let verb_len = verb_words(argv)
        .split(' ')
        .filter(|w| !w.is_empty())
        .count();
    let verb_at = argv
        .iter()
        .skip(1)
        .position(|t| !t.starts_with('-'))
        .map_or(0, |p| p + 1);
    let norm: Vec<String> = argv
        .iter()
        .enumerate()
        .map(|(i, t)| {
            if verb_len > 0 && (verb_at..verb_at + verb_len).contains(&i) {
                String::new()
            } else {
                // The bip39 lists hold NFKD bytes (Korean, Spanish, French);
                // a typed phrase is usually NFC.
                unicode_normalization::UnicodeNormalization::nfkd(t.trim())
                    .collect::<String>()
                    .to_lowercase()
            }
        })
        .collect();
    let mut best: Option<(usize, usize)> = None;
    for lang in bip39::Language::ALL.iter().copied() {
        let mut i = 1;
        while i < norm.len() {
            if lang.find_word(&norm[i]).is_none() {
                i += 1;
                continue;
            }
            let start = i;
            while i < norm.len() && lang.find_word(&norm[i]).is_some() {
                i += 1;
            }
            if i - start >= PHRASE_RUN {
                if best.is_none_or(|(s, _)| start < s) {
                    best = Some((start, i - 1));
                }
                break;
            }
        }
    }
    best
}

/// `repair --ms1` with its value omitted (`--ms1 --in FILE` reads the ms1
/// from the file, `design/SPEC_repair_move.md` §2.1): the next token is a
/// `--flag`, so it is not `--ms1`'s value.
fn ms1_without_value(flag: &str, next: &str, argv: &[String]) -> bool {
    flag == "--ms1"
        && subcommand_word(argv) == Some("repair")
        && next.starts_with("--")
        && next.len() > 2
}

/// The argv positions this guard judged SECRET (a finding): each table flag's
/// `--flag=value` token, or the value token after a bare table flag, whose
/// value [`classify`] refuses. The value-shape layer (`argv_shape`) leaves
/// those to this guard, so a flag-keyed secret keeps today's verdict,
/// `Admitted` included (`design/SPEC_repair_move.md` §3.2 item 6). A table
/// value this guard judged clean (a public node such as `--from xpub=`, a
/// public slot subkey, `--share xpub=`) is NOT listed: the value-shape tests
/// still run on it (T1 review r1 I1).
pub fn value_positions(argv: &[String]) -> Vec<usize> {
    let mut out = Vec::new();
    for (i, token) in argv.iter().enumerate().skip(1) {
        for e in TABLE {
            if let Some(v) = inline_value(token, e.flag) {
                if classify(e, v, argv, i).is_some() {
                    out.push(i);
                }
                break;
            }
            if token == e.flag {
                if let Some(v) = argv
                    .get(i + 1)
                    .filter(|v| !ms1_without_value(e.flag, v, argv))
                {
                    if classify(e, v, argv, i).is_some() {
                        out.push(i + 1);
                    }
                }
                break;
            }
        }
    }
    out
}

/// A value with no `=` on a node-shaped flag. The flag's own value parser
/// rejects it and clap's exit-64 error ECHOES the whole value, so the guard
/// cannot tell material from a typo and refuses it, with the flag's own channel
/// text. The private channels (`-`, `@env:`, empty) hold no material and pass.
///
/// `word-card --from` is the one `--from` that is not node-shaped: it takes a
/// bare public `mk1`/`md1` card (see `word_card.rs`), so it is exempt.
fn shapeless(
    flag: &str,
    value: &str,
    argv: &[String],
    sub: Option<&str>,
    position: usize,
) -> Option<Finding> {
    if sub == Some("word-card") || (!value.contains('=') && is_private_channel_value(value, true)) {
        return None;
    }
    Some(Finding {
        flag: flag.to_string(),
        class: class_of_token(""),
        channel: channel_for(
            flag,
            sub,
            (flag == "--from" && value == "ms1").then_some("ms1="),
            argv,
        )?,
        position,
        through: None,
    })
}

/// An ms1 share is not this guard's (Brian 2026-11-29, Batch 5b): a table
/// value that holds one is judged by `argv_shape` (§3.2 item 4), accepted with
/// a warning. Only the `ms1` token's value counts, so `--from phrase=<ms1>`
/// stays refused.
fn ms1_card(token: &str, material: &str) -> bool {
    token == "ms1" && crate::argv_shape::looks_like_ms1(material)
}

fn classify(entry: &Entry, value: &str, argv: &[String], position: usize) -> Option<Finding> {
    let sub = subcommand_word(argv);
    match entry.shape {
        Shape::NodeEquals => {
            let Some((token, material)) = value.split_once('=') else {
                return shapeless(entry.flag, value, argv, sub, position);
            };
            if crate::cmd::convert::NodeType::from_token(token).is_none() {
                return shapeless(entry.flag, value, argv, sub, position);
            }
            if !SECRET_NODE_TYPES_ARGV.contains(&token) {
                return None;
            }
            if is_private_channel_value(material, true) || ms1_card(token, material) {
                return None;
            }
            Some(Finding {
                flag: format!("--from {token}="),
                class: class_of_token(token),
                channel: channel_for("--from", sub, Some(&format!("{token}=")), argv)?,
                position,
                through: None,
            })
        }
        Shape::SlotEquals => {
            // `@<index>.<subkey>=<material>`
            let Some((head, material)) = value.split_once('=') else {
                return shapeless(entry.flag, value, argv, sub, position);
            };
            let Some((index, subkey)) = head
                .strip_prefix('@')
                .and_then(|h| h.split_once('.'))
                .filter(|(i, k)| {
                    i.parse::<u8>().is_ok()
                        && crate::slot_input::SlotSubkey::from_token(k).is_some()
                })
            else {
                return shapeless(entry.flag, value, argv, sub, position);
            };
            if !SECRET_SLOT_SUBKEYS.contains(&subkey) {
                return None;
            }
            if is_private_channel_value(material, true) || ms1_card(subkey, material) {
                return None;
            }
            Some(Finding {
                flag: format!("--slot @{index}.{subkey}="),
                class: class_of_token(subkey),
                channel: channel_for("--slot", sub, Some(&format!("@{index}.{subkey}=")), argv)?,
                position,
                through: None,
            })
        }
        Shape::Share => {
            if sub == Some("seed-xor") {
                let Some((token, material)) = value.split_once('=') else {
                    return shapeless(entry.flag, value, argv, sub, position);
                };
                if crate::cmd::convert::NodeType::from_token(token).is_none() {
                    return shapeless(entry.flag, value, argv, sub, position);
                }
                if !SECRET_NODE_TYPES_ARGV.contains(&token) {
                    return None;
                }
                if is_private_channel_value(material, true) || ms1_card(token, material) {
                    return None;
                }
                return Some(Finding {
                    flag: format!("--share {token}="),
                    class: class_of_token(token),
                    channel: channel_for("--share", sub, Some(&format!("{token}=")), argv)?,
                    position,
                    through: None,
                });
            }
            if is_private_channel_value(value, true) || crate::argv_shape::looks_like_ms1(value) {
                return None;
            }
            Some(Finding {
                flag: entry.flag.to_string(),
                class: "a share of a seed (recovers the secret with K others)",
                channel: channel_for(entry.flag, sub, None, argv)?,
                position,
                through: None,
            })
        }
        Shape::Whole { class, sentinel } => {
            if is_private_channel_value(value, sentinel)
                || (entry.flag == "--ms1" && crate::argv_shape::looks_like_ms1(value))
            {
                return None;
            }
            Some(Finding {
                flag: entry.flag.to_string(),
                class,
                channel: channel_for(entry.flag, sub, None, argv)?,
                position,
                through: None,
            })
        }
    }
}

/// The refusal, as printed.
///
/// **NAMES THE CLASS AND THE POSITION, NEVER THE BODY OR ITS LENGTH.** Printing the value back
/// would put the material in a *second* public place — the defect this refusal
/// exists to name.
///
/// The purge paragraph comes from the shared crate
/// (`mnemonic_io_lib::remedy::history_purge_block`) rather than being written
/// again here: `mt`'s wording is disqualified on evidence (it advises zsh
/// operators `history -d`, which does not delete, and tells fish operators to
/// match on the bearer material — typing the secret into history a second
/// time), and the crate's text was measured against real shells.
///
/// It matches on the bare word `mnemonic`, and the pattern is fixed rather than
/// derived from argv. `me`'s equivalent has to build a subcommand allowlist
/// because a bare `me` would make `sed '/\bme\b/d'` eat `make`, `time` and
/// `/home/me`; `mnemonic` is a distinctive enough word to need no such widening,
/// and a fixed pattern cannot admit material into a `sed` expression at all.
pub fn refusal_message(findings: &[Finding]) -> String {
    let mut s = String::new();
    for f in findings {
        match f.through {
            // E6: engrave's plural subject (me-cli main.rs, f9f4e914).
            Some(last) => s.push_str(&format!(
                "arguments {} through {last} on ARGV ({}) are {}. Nothing about \
                 them is printed here.\n      ",
                f.position, f.flag, f.class,
            )),
            None => s.push_str(&format!(
                "argument {} on ARGV ({}) is {}. Nothing about it is \
                 printed here.\n      ",
                f.position, f.flag, f.class,
            )),
        }
    }
    s.push_str(
        "Refused BEFORE the command line was parsed; nothing was read and \
         nothing was written.\n      \
         argv is public: /proc, `ps` and your shell history all keep a copy, so \
         the argument parser must not be allowed to echo it back in an error \
         message.\n      \
         Use a private channel instead -- these exist today:\n",
    );
    let mut channels: Vec<&str> = findings.iter().map(|f| f.channel.as_str()).collect();
    channels.sort_unstable();
    channels.dedup();
    for c in channels {
        s.push_str(&format!("      \x20   {c}\n"));
    }
    s.push('\n');
    s.push_str("      ");
    s.push_str(crate::argv_shape::SEEN);
    s.push_str("\n      ");
    if crate::argv_shape::line_broken() {
        s.push_str(crate::argv_shape::LINE_BREAK);
        s.push_str("\n      ");
    }
    s.push_str(&mnemonic_io_lib::remedy::history_purge_block("mnemonic"));
    s.push_str("\n      ");
    s.push_str(&crate::argv_shape::look_after("mnemonic"));
    s.push_str(&format!(
        "\n      If argv is safe where you are -- a single-user air-gapped box, \
         an amnesic Tails session -- `{OVERRIDE_FLAG}` proceeds. It is greppable, \
         so a reviewer can find every place a script opted in."
    ));
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(v: &[&str]) -> Vec<String> {
        std::iter::once("mnemonic")
            .chain(v.iter().copied())
            .map(String::from)
            .collect()
    }

    fn findings(v: &[&str]) -> Vec<Finding> {
        match inspect(&argv(v)) {
            Verdict::Refuse(f) => f,
            Verdict::Clean => panic!("expected a refusal, got Clean"),
            Verdict::Admitted => panic!("expected a refusal, got Admitted"),
        }
    }

    #[test]
    fn node_equals_is_refused_for_every_argv_secret_node_type() {
        // Generated from the const, so a tenth token cannot be added without
        // this test seeing it.
        for token in SECRET_NODE_TYPES_ARGV {
            let f = findings(&[
                "convert",
                "--from",
                &format!("{token}=material"),
                "--to",
                "xpub",
            ]);
            assert_eq!(f.len(), 1, "{token}: expected exactly one finding");
            assert_eq!(f[0].flag, format!("--from {token}="));
            assert_eq!(f[0].channel, format!("--from {token}=-"));
        }
    }

    #[test]
    fn a_watch_only_node_type_is_not_refused() {
        // `xpub` is not in SECRET_NODE_TYPES_ARGV, and watch-only material stays
        // on argv by ruling (spec section 4).
        assert!(matches!(
            inspect(&argv(&[
                "convert",
                "--from",
                "xpub=xpub6...",
                "--to",
                "address"
            ])),
            Verdict::Clean
        ));
    }

    #[test]
    fn the_existing_private_channels_are_exempt() {
        for value in ["phrase=-", "phrase=@env:SEED"] {
            assert!(
                matches!(
                    inspect(&argv(&["convert", "--from", value, "--to", "xpub"])),
                    Verdict::Clean
                ),
                "{value} is an existing private channel; refusing it removes the remedy"
            );
        }
        assert!(matches!(
            inspect(&argv(&["repair", "--ms1", "-"])),
            Verdict::Clean
        ));
        assert!(matches!(
            inspect(&argv(&[
                "convert",
                "--passphrase",
                "@env:PW",
                "--from",
                "xpub=x"
            ])),
            Verdict::Clean
        ));
    }

    /// F-687: `-` on `--passphrase` IS a stdin channel now, on every
    /// subcommand (`passphrase_input`), so the guard exempts it exactly as it
    /// exempts `--ms1 -` and `--digits -`. Before F-687 it was a
    /// one-character VALUE and this test asserted the refusal.
    #[test]
    fn a_dash_passphrase_is_a_channel() {
        assert!(matches!(
            inspect(&argv(&["convert", "--passphrase", "-", "--from", "xpub=x"])),
            Verdict::Clean
        ));
        assert!(matches!(
            inspect(&argv(&["convert", "--passphrase=-", "--from", "xpub=x"])),
            Verdict::Clean
        ));
        // F-687b: the same rule on `--bip38-passphrase` and
        // `--decrypt-password` (both spellings).
        for a in [
            &["convert", "--bip38-passphrase", "-", "--from", "xpub=x"][..],
            &["convert", "--bip38-passphrase=-", "--from", "xpub=x"][..],
            &[
                "electrum-decrypt",
                "--decrypt-password",
                "-",
                "--ciphertext",
                "x",
            ][..],
            &["import-wallet", "--decrypt-password=-", "--blob", "x"][..],
            &[
                "import-wallet",
                "--decrypt-password",
                "@env:PW",
                "--blob",
                "x",
            ][..],
        ] {
            assert!(matches!(inspect(&argv(a)), Verdict::Clean), "{a:?}");
        }
        // ...and a literal is still refused, naming all three channels.
        let f = findings(&["convert", "--bip38-passphrase", "pw", "--from", "xpub=x"]);
        assert_eq!(f[0].flag, "--bip38-passphrase");
        assert!(
            f[0].channel.contains("--bip38-passphrase -"),
            "{}",
            f[0].channel
        );
        assert!(f[0].channel.contains("--bip38-passphrase @env:VAR"));
        let f = findings(&["import-wallet", "--decrypt-password", "pw", "--blob", "x"]);
        assert!(
            f[0].channel.contains("--decrypt-password -"),
            "{}",
            f[0].channel
        );
    }

    #[test]
    fn slot_subkeys_are_keyed_off_the_taxonomy() {
        for subkey in SECRET_SLOT_SUBKEYS {
            let f = findings(&["bundle", "--slot", &format!("@2.{subkey}=material")]);
            assert_eq!(f[0].flag, format!("--slot @2.{subkey}="));
            assert_eq!(f[0].channel, format!("--slot @2.{subkey}=-"));
        }
        // `xpub` is a slot subkey and is NOT secret-bearing.
        assert!(matches!(
            inspect(&argv(&["bundle", "--slot", "@0.xpub=xpub6..."])),
            Verdict::Clean
        ));
    }

    #[test]
    fn the_inline_equals_form_is_seen_too() {
        let f = findings(&["convert", "--from=phrase=material", "--to", "xpub"]);
        assert_eq!(f[0].flag, "--from phrase=");
        let f = findings(&["convert", "--passphrase=hunter2", "--from", "xpub=x"]);
        assert_eq!(f[0].flag, "--passphrase");
    }

    #[test]
    fn every_occurrence_is_reported_not_just_the_first() {
        let f = findings(&[
            "bundle",
            "--slot",
            "@0.phrase=one",
            "--slot",
            "@1.phrase=two",
            "--passphrase",
            "pw",
        ]);
        assert_eq!(f.len(), 3, "one finding per leak site");
    }

    #[test]
    fn the_override_admits() {
        assert!(matches!(
            inspect(&argv(&[
                "convert",
                OVERRIDE_FLAG,
                "--from",
                "phrase=material",
                "--to",
                "xpub"
            ])),
            Verdict::Admitted
        ));
    }

    /// A flag's own VALUE must not be able to spoof the override.
    #[test]
    fn a_value_equal_to_the_override_does_not_grant_it() {
        assert!(matches!(
            inspect(&argv(&[
                "convert",
                "--passphrase",
                OVERRIDE_FLAG,
                "--from",
                "phrase=material",
                "--to",
                "xpub"
            ])),
            Verdict::Refuse(_)
        ));
    }

    #[test]
    fn the_message_never_carries_the_material() {
        let secret = "correct horse battery staple";
        let f = findings(&["convert", "--passphrase", secret, "--from", "xpub=x"]);
        let msg = refusal_message(&f);
        assert!(!msg.contains(secret), "the refusal echoed the value: {msg}");
        assert!(!msg.contains("staple"));
        assert!(
            !msg.contains("characters"),
            "the refusal gave a count: {msg}"
        );
        assert!(msg.contains("--passphrase-stdin"));
        assert!(msg.contains("--passphrase -"));
        assert!(msg.contains("--passphrase @env:VAR"));
    }

    /// Section 6h: the remedy must not forward-reference a channel that does not
    /// exist. `--in` exists on NO `mnemonic` verb -- checked against the whole
    /// binary's flag surface by `tests/cli_p3_argv_refusal.rs` -- and must never
    /// be advised.
    #[test]
    fn the_message_never_advises_a_nonexistent_channel() {
        let f = findings(&["convert", "--from", "phrase=x", "--to", "xpub"]);
        let msg = refusal_message(&f);
        assert!(!msg.contains("--in "), "`--in` exists on no mnemonic verb");
        assert!(!msg.contains("--in\n"));
    }

    /// The purge text is the crate's, and the zsh trap is NAMED without being
    /// OFFERED. A naive `!contains("history -d")` would fail on the warning
    /// itself, so the assertion is that no RECIPE offers it.
    #[test]
    fn the_purge_block_warns_about_history_d_without_offering_it() {
        let f = findings(&["convert", "--from", "phrase=x", "--to", "xpub"]);
        let msg = refusal_message(&f);
        assert!(msg.contains("history -d"));
        for (shell, recipe) in mnemonic_io_lib::remedy::history_purge_recipes("mnemonic") {
            assert!(
                !recipe.contains("history -d"),
                "{shell} recipe offers the trap"
            );
        }
    }

    #[test]
    fn ms1_channel_follows_the_subcommand_that_has_one() {
        let f = findings(&["repair", "--ms1", "ms1abc"]);
        assert_eq!(f[0].channel, "--ms1 -");
        let f = findings(&["inspect", "--ms1", "ms1abc"]);
        assert_eq!(f[0].channel, "--ms1 -");
        let f = findings(&["xpub-search", "path-of-xpub", "--ms1", "ms1abc"]);
        assert_eq!(f[0].channel, "--ms1-stdin");
    }

    /// tk175-export-wallet-slot-echo (architect-secret-mn-decisions-1124 T7):
    /// `--slot` on `export-wallet` is refused for a shapeless value and for a
    /// secret subkey, with the watch-only channel text.
    #[test]
    fn tk175_export_wallet_slot_echo_is_refused_with_channel_text() {
        let want = "--slot @N.xpub=<xpub>   (export-wallet is watch-only; a secret goes to mnemonic bundle)";
        for v in ["a b c", "@0.phrase=material", "@0.xprv=material"] {
            let f = findings(&["export-wallet", "--slot", v]);
            assert_eq!(f.len(), 1, "{v}");
            assert_eq!(f[0].channel, want, "{v}");
        }
        // A public subkey is not material and passes.
        assert!(matches!(
            inspect(&argv(&["export-wallet", "--slot", "@0.xpub=xpub6abc"])),
            Verdict::Clean
        ));
    }

    /// pp-s2-2 (T4, passphrase convention rule 9): the refusal gives the
    /// position, never the length.
    #[test]
    fn pp_s2_2_refusal_gives_position_not_count() {
        let f = findings(&[
            "convert",
            "--passphrase",
            "correct horse",
            "--from",
            "xpub=x",
        ]);
        let msg = refusal_message(&f);
        assert!(msg.contains("argument "), "{msg}");
        assert!(!msg.contains("characters"), "{msg}");
        assert!(!msg.contains("13"), "{msg}");
    }

    /// F-688 / F-353: `--ms1` on `verify-bundle` and `import-wallet` is refused
    /// and names the channel each verb really has.
    #[test]
    fn ms1_on_verify_bundle_and_import_wallet_is_refused_with_its_channel() {
        let f = findings(&["verify-bundle", "--ms1", "ms1abc"]);
        assert_eq!(
            f[0].channel,
            "--ms1 -   (stdin, one card; or --ms1 @env:VAR)"
        );
        let f = findings(&["import-wallet", "--ms1", "ms1abc"]);
        assert_eq!(f[0].channel, "--ms1 @env:VAR");
    }

    /// A value with no `=` on `--from`, `--slot` and `seed-xor --share` is
    /// refused (clap would echo it); the private channels pass.
    #[test]
    fn a_shapeless_value_is_refused_on_every_node_shaped_flag() {
        for (a, flag, channel) in [
            (
                &["convert", "--from", "a b c"][..],
                "--from",
                "--from phrase=-",
            ),
            (
                &["bundle", "--slot", "a b c"][..],
                "--slot",
                "--slot @N.phrase=-",
            ),
            (
                &["seed-xor", "combine", "--share", "a b c"][..],
                "--share",
                "--share phrase=-   (stdin, one share; or --share phrase=@env:VAR, once per share)",
            ),
        ] {
            let f = findings(a);
            assert_eq!(f.len(), 1, "{a:?}");
            assert_eq!(f[0].flag, flag);
            assert_eq!(f[0].channel, channel);
        }
        for v in ["-", "@env:X", ""] {
            assert!(matches!(
                inspect(&argv(&["convert", "--from", v])),
                Verdict::Clean
            ));
        }
    }

    /// F-688 / F-351: `--share` on the three `combine` verbs.
    #[test]
    fn share_is_refused_on_every_combine_verb() {
        for sub in ["ms-shares", "slip39"] {
            let f = findings(&[sub, "combine", "--share", "ms1abc"]);
            assert_eq!(f[0].flag, "--share");
            assert!(f[0].channel.contains("--share @env:VAR"));
        }
        let f = findings(&["seed-xor", "combine", "--share", "phrase=a b c"]);
        assert_eq!(f[0].flag, "--share phrase=");
        assert!(f[0].channel.contains("--share phrase=@env:VAR"));
        for v in [
            &["ms-shares", "combine", "--share", "-"][..],
            &["ms-shares", "combine", "--share", "@env:S"][..],
            &["seed-xor", "combine", "--share", "phrase=-"][..],
            &["seed-xor", "combine", "--share", "phrase=@env:S"][..],
        ] {
            assert!(matches!(inspect(&argv(v)), Verdict::Clean), "{v:?}");
        }
    }

    /// `--slot`'s channel is the `-` sentinel on `bundle`/`verify-bundle` and
    /// the `@env:` sentinel on `import-wallet`, where `-` is taken literally.
    /// `export-wallet` refuses secret slots itself, so there is nothing to name.
    #[test]
    fn slot_channel_follows_the_subcommand_too() {
        let f = findings(&["bundle", "--slot", "@0.phrase=material"]);
        assert_eq!(f[0].channel, "--slot @0.phrase=-");
        let f = findings(&["verify-bundle", "--slot", "@0.phrase=material"]);
        assert_eq!(f[0].channel, "--slot @0.phrase=-");
        let f = findings(&["import-wallet", "--slot", "@0.phrase=material"]);
        assert_eq!(f[0].channel, "--slot @0.phrase=@env:VAR");
        let f = findings(&["export-wallet", "--slot", "@0.phrase=material"]);
        assert!(f[0].channel.contains("export-wallet is watch-only"));
    }

    /// The subcommand read must survive a leading global flag, and both of
    /// `mnemonic`'s root globals are booleans — which is the whole safety
    /// argument for reading the first non-`-` token literally.
    #[test]
    fn subcommand_word_survives_a_global_flag() {
        let a = argv(&["--no-auto-repair", "inspect", "--ms1", "ms1abc"]);
        assert_eq!(subcommand_word(&a), Some("inspect"));
        let f = findings(&["--no-auto-repair", "inspect", "--ms1", "ms1abc"]);
        assert_eq!(f[0].channel, "--ms1 -");
    }

    // ---- R-tk5: the printed channel is always one the verb reads ----------

    /// FIX §2a, verbatim: `token | channel line`.
    const SHARE_CHANNELS: &str = "\
phrase | --share phrase=-   (stdin, one share; or --share phrase=@env:VAR, once per share)
entropy | --share phrase=-   (stdin, one share; or --share phrase=@env:VAR, once per share; seed-xor combine reads phrase= only, not entropy=; mnemonic convert --from entropy=- --to phrase prints one)
ms1 | --share phrase=-   (stdin, one share; or --share phrase=@env:VAR, once per share; seed-xor combine reads phrase= only, not ms1=; mnemonic convert --from ms1=- --to phrase prints one)
xprv | --share phrase=-   (stdin, one share; or --share phrase=@env:VAR, once per share; seed-xor combine reads phrase= only, not xprv=)
wif | --share phrase=-   (stdin, one share; or --share phrase=@env:VAR, once per share; seed-xor combine reads phrase= only, not wif=)
bip38 | --share phrase=-   (stdin, one share; or --share phrase=@env:VAR, once per share; seed-xor combine reads phrase= only, not bip38=)
electrum-phrase | --share phrase=-   (stdin, one share; or --share phrase=@env:VAR, once per share; seed-xor combine reads phrase= only, not electrum-phrase=)
seedqr | --share phrase=-   (stdin, one share; or --share phrase=@env:VAR, once per share; seed-xor combine reads phrase= only, not seedqr=; mnemonic convert --from seedqr=- --to phrase prints one)
minikey | --share phrase=-   (stdin, one share; or --share phrase=@env:VAR, once per share; seed-xor combine reads phrase= only, not minikey=)
";

    /// FIX §2b item 4, verbatim: `V | typed token | channel line` (171 cells).
    const FROM_CHANNELS: &str = include_str!("../tests/fixtures/rtk5f_from_channels.txt");

    /// M2: every `SECRET_NODE_TYPES_ARGV` token gets exactly the 2a line, so a
    /// token added to the table fails here until the rule covers it.
    #[test]
    fn rtk5m_share_channel_all_nine_tokens() {
        let want: Vec<(&str, &str)> = SHARE_CHANNELS
            .lines()
            .map(|l| l.split_once(" | ").unwrap())
            .collect();
        assert_eq!(want.len(), 9);
        assert_eq!(
            SECRET_NODE_TYPES_ARGV.len(),
            9,
            "a token was added: extend 2a"
        );
        for token in SECRET_NODE_TYPES_ARGV {
            let f = findings(&[
                "seed-xor",
                "combine",
                "--share",
                &format!("{token}=material"),
            ]);
            assert_eq!(f.len(), 1, "{token}");
            let (_, line) = want.iter().find(|(t, _)| t == token).expect(token);
            assert_eq!(&f[0].channel, line, "{token}");
        }
        // A shapeless value is the `phrase` line.
        let f = findings(&["seed-xor", "combine", "--share", "garbage"]);
        assert_eq!(f[0].channel, want[0].1);
    }

    /// The V words for each of the 19 surfaces, as typed on a command line.
    fn verb_args(v: &str) -> Vec<&str> {
        match v {
            "(no verb)" => vec![],
            other => other.split(' ').collect(),
        }
    }

    #[test]
    fn rtk5f_from_channel_all_verbs_all_tokens() {
        let mut cells = 0;
        for line in FROM_CHANNELS.lines() {
            let mut it = line.splitn(3, " | ");
            let (v, t, want) = (it.next().unwrap(), it.next().unwrap(), it.next().unwrap());
            let mut a = verb_args(v);
            a.push("--from");
            let value = format!("{t}=material");
            a.push(&value);
            let f = findings(&a);
            assert_eq!(f.len(), 1, "{v} {t}");
            assert_eq!(f[0].channel, want, "{v} | {t}");
            // The pure function, with V taken from the argv (V "(no verb)" is empty).
            let vw = if v == "(no verb)" { "" } else { v };
            assert_eq!(from_channel(vw, Some(t)), want, "{v} | {t}");
            cells += 1;
        }
        assert_eq!(cells, 171);
        // t = None (a shapeless value): `--from F=-` or the V's none-on line.
        let mut none_cells = 0;
        let mut vs: Vec<&str> = FORMS.iter().map(|(k, _)| *k).collect();
        vs.extend([
            "convert",
            "word-card",
            "bundle",
            "inspect",
            "seed-xor combine",
            "xpub-search path-of-xpub",
            "",
        ]);
        for v in vs {
            let want = match forms_of(v) {
                Some(f) => format!("--from {}=-", f[0]),
                None if v == "convert" => "--from phrase=-".to_string(),
                None if v.is_empty() => "none on `mnemonic`; see `mnemonic --help`".to_string(),
                None => format!("none on `mnemonic {v}`; see `mnemonic {v} --help`"),
            };
            assert_eq!(from_channel(v, None), want, "{v:?}");
            none_cells += 1;
        }
        assert_eq!(none_cells, 19);
        assert_eq!(cells + none_cells, 190);
    }

    /// The shapeless arm, end to end (not `word-card`, which exempts a bare
    /// public card): V comes from the tree, never from the value.
    #[test]
    fn rtk5f_shapeless_from_takes_v_from_the_tree() {
        let f = findings(&["bundle", "--from", "abandon about"]);
        assert_eq!(
            f[0].channel,
            "none on `mnemonic bundle`; see `mnemonic bundle --help`"
        );
        let f = findings(&["--from", "abandon about"]);
        assert_eq!(f[0].channel, "none on `mnemonic`; see `mnemonic --help`");
        let f = findings(&["seedqr", "decode", "--from", "abandon about"]);
        assert_eq!(f[0].channel, "--from seedqr=-");
        let f = findings(&["--from", "phrase=abandon about"]);
        assert!(!f[0].channel.contains("abandon"), "{}", f[0].channel);
    }

    /// The set of subcommand paths that declare `--from` equals FORMS' keys
    /// plus `convert` and `word-card`.
    #[test]
    fn rtk5f_from_forms_keys_match_clap_tree() {
        use clap::CommandFactory;
        fn walk(cmd: &clap::Command, path: &str, out: &mut Vec<String>) {
            for sub in cmd.get_subcommands() {
                let p = if path.is_empty() {
                    sub.get_name().to_string()
                } else {
                    format!("{path} {}", sub.get_name())
                };
                if sub.get_arguments().any(|a| a.get_long() == Some("from")) {
                    out.push(p.clone());
                }
                walk(sub, &p, out);
            }
        }
        let mut have = Vec::new();
        walk(&crate::cli::Cli::command(), "", &mut have);
        have.sort();
        let mut want: Vec<String> = FORMS.iter().map(|(k, _)| k.to_string()).collect();
        want.extend(["convert".to_string(), "word-card".to_string()]);
        want.sort();
        assert_eq!(have, want);
        assert_eq!(want.len(), 14);
    }

    /// `verify-bundle` shares `restore.rs`'s `--from` check, so its FORMS row
    /// is restore's, and restore's row is the NodeType set that check names.
    #[test]
    fn rtk5f_verify_bundle_forms_match_restore_nodes() {
        assert_eq!(forms_of("verify-bundle"), forms_of("restore"));
        let src = include_str!("cmd/restore.rs");
        assert!(
            src.contains("NodeType::Ms1 | NodeType::Phrase | NodeType::Entropy | NodeType::Seedqr"),
            "restore.rs's --from check changed: update FORMS"
        );
        assert_eq!(
            forms_of("restore"),
            Some(&["phrase", "entropy", "ms1", "seedqr"][..])
        );
    }
}
