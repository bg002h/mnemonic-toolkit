//! `mnemonic xpub-search` umbrella subcommand — v0.26.0.
//!
//! Realizes `design/PLAN_v0_26_0_xpub_search.md` C1 scaffolding + phase P1
//! `path-of-xpub`. C2/C3/C4 commits extend `XpubSearchCommand` with new
//! variants and `XpubSearchJson` with new tagged-enum arms; this file's
//! shape is designed for parallel-disjoint commits (small mechanical merges
//! when other modes land).
//!
//! ## SPEC anchors
//!
//! - `§3` P1 path-of-xpub
//! - `§9.5` per-mode JSON envelope (`schema_version: "1"`, `tag = "mode"`)
//! - `§9.4` `XpubSearchNoMatch` exit-4 routing
//!
//! ## JSON envelope
//!
//! ```text
//! {"schema_version": "1", "mode": "path-of-xpub", "result": "match", ...}
//! ```
//!
//! The top-level `schema_version` field is always emitted; the per-mode body
//! is flattened-with-tag (`#[serde(flatten)]` + `tag = "mode"`). `tag = "mode"`
//! deviates from the project's `tag = "kind"` convention (`InspectJson`,
//! `RepairJson`) — see CHANGELOG `### Added` for the rationale.

use crate::error::ToolkitError;
use clap::{Args, Subcommand};
use serde::Serialize;
use std::io::{Read, Write};

pub mod account_of_descriptor;
pub mod account_search;
pub mod address_of_seed;
pub mod address_of_xpub;
pub mod address_search;
pub mod candidate_paths;
pub mod descriptor_intake;
pub mod passphrase_of_xpub;
pub mod passphrase_search;
pub mod path_of_xpub;
pub mod path_search;
pub mod seed_intake;
pub mod seed_search;
pub mod target_intake;

// Re-export the per-mode result struct so the unit-cell-in-tests reaches it
// via `mnemonic_toolkit::cmd::xpub_search::PathOfXpubResult`.
/// The network rule for path-of-xpub / passphrase-of-xpub (Spec B R8a.7):
/// `--target-xpub` against the run (`--network`, default mainnet), before
/// any search. A target that does not resolve is left to the verb.
pub(crate) fn target_xpub_network_check<E: Write>(
    target_raw: &str,
    network: crate::network::CliNetwork,
    stderr: &mut E,
) -> Result<(), ToolkitError> {
    use crate::network_rule::{xpub_key_source, Input, RunNet, Source, Thing, Who};
    let sources: Vec<Source> = target_intake::resolve_target_xpub(target_raw)
        .ok()
        .map(|(x, _)| {
            Source::Key(xpub_key_source(
                Who::plain("--target-xpub"),
                &x,
                target_raw,
                None,
            ))
        })
        .into_iter()
        .collect();
    let mut input = Input::new(RunNet::from_defaulted(network), sources, Thing::Key);
    input.seed_only = true;
    crate::network_rule::enforce(&input, stderr)
}

pub use account_of_descriptor::AccountOfDescriptorResult;
pub use address_of_seed::AddressOfSeedResult;
pub use address_of_xpub::AddressOfXpubResult;
pub use passphrase_of_xpub::PassphraseOfXpubResult;
pub use path_of_xpub::PathOfXpubResult;

/// Umbrella `xpub-search` args. Defers to `XpubSearchCommand` for the
/// per-mode dispatch.
#[derive(Args, Debug)]
pub struct XpubSearchArgs {
    #[command(subcommand)]
    pub command: XpubSearchCommand,
}

#[derive(Subcommand, Debug)]
pub enum XpubSearchCommand {
    /// Given a seed + target xpub, find the BIP-32 path under the seed that
    /// produces the xpub.
    PathOfXpub(path_of_xpub::PathOfXpubArgs),
    /// Given a seed + descriptor, identify which cosigner role(s) and
    /// account(s) the seed plays in the descriptor.
    AccountOfDescriptor(account_of_descriptor::AccountOfDescriptorArgs),
    /// Given a single-sig xpub + one or more target addresses, find the
    /// chain/index under the xpub that produces each address.
    AddressOfXpub(address_of_xpub::AddressOfXpubArgs),
    /// Given a seed + a specific passphrase + target xpub, verify whether
    /// the passphrase produces the xpub at a standard path. P1 with a
    /// mandatory passphrase group.
    PassphraseOfXpub(passphrase_of_xpub::PassphraseOfXpubArgs),
    /// Given one or more seeds + one or more target addresses, search the
    /// common paths (and, for multisig, the key-to-slot map) for the wallet
    /// that holds them, and print the `bundle` command that mints it.
    AddressOfSeed(address_of_seed::AddressOfSeedArgs),
}

pub fn run<R: Read, W: Write, E: Write>(
    args: &XpubSearchArgs,
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
    no_auto_repair: bool,
) -> Result<u8, ToolkitError> {
    match &args.command {
        XpubSearchCommand::PathOfXpub(a) => {
            path_of_xpub::run_path_of_xpub(a, stdin, stdout, stderr, no_auto_repair)
        }
        XpubSearchCommand::AccountOfDescriptor(a) => {
            account_of_descriptor::run_account_of_descriptor(
                a,
                stdin,
                stdout,
                stderr,
                no_auto_repair,
            )
        }
        XpubSearchCommand::AddressOfXpub(a) => {
            address_of_xpub::run_address_of_xpub(a, stdin, stdout, stderr, no_auto_repair)
        }
        XpubSearchCommand::PassphraseOfXpub(a) => {
            passphrase_of_xpub::run_passphrase_of_xpub(a, stdin, stdout, stderr, no_auto_repair)
        }
        XpubSearchCommand::AddressOfSeed(a) => {
            address_of_seed::run_address_of_seed(a, stdin, stdout, stderr, no_auto_repair)
        }
    }
}

// ---------------------------------------------------------------------------
// JSON envelope (§9.5)
// ---------------------------------------------------------------------------

/// Top-level JSON envelope. Always emits `schema_version: "1"` at the top
/// level; the per-mode body is `#[serde(flatten)]`'d so the resulting JSON
/// has shape `{"schema_version":"1","mode":"<mode>","result":"...",...}`.
#[derive(Debug, Serialize)]
pub struct XpubSearchEnvelope {
    pub schema_version: &'static str,
    #[serde(flatten)]
    pub body: XpubSearchJson,
}

/// Per-mode tagged-enum body. `tag = "mode"` deviates from the project's
/// `tag = "kind"` (per CHANGELOG `### Added` rationale: "mode" is the natural
/// domain term for `xpub-search`'s four sub-modes; "kind" would conflict
/// with `RepairJson`'s `kind: "ms1"|"mk1"|"md1"` per-card semantic).
#[derive(Debug, Serialize)]
#[serde(tag = "mode", rename_all = "kebab-case")]
pub enum XpubSearchJson {
    PathOfXpub(PathOfXpubResult),
    AccountOfDescriptor(AccountOfDescriptorResult),
    AddressOfXpub(AddressOfXpubResult),
    PassphraseOfXpub(PassphraseOfXpubResult),
    AddressOfSeed(AddressOfSeedResult),
}

#[cfg(test)]
mod tests {
    //! Unit cell: `XpubSearchEnvelope` serde round-trip. Pins the
    //! `#[serde(flatten)]` + inner `tag = "mode"` shape (known-tricky serde
    //! pattern) against accidental breakage. Per plan §10 C1 cell list.

    use super::*;

    #[test]
    fn xpub_search_envelope_serde_round_trip_match() {
        let envelope = XpubSearchEnvelope {
            schema_version: "1",
            body: XpubSearchJson::PathOfXpub(PathOfXpubResult::Match {
                path: "m/84'/0'/0'".to_string(),
                template: "bip84".to_string(),
                account: Some(0),
                target_xpub_canonical: "xpub6...".to_string(),
                target_xpub_variant: Some("zpub"),
                searched_count: 140,
            }),
        };
        let v = serde_json::to_value(&envelope).expect("serialize");
        assert_eq!(v["schema_version"], "1");
        assert_eq!(v["mode"], "path-of-xpub");
        assert_eq!(v["result"], "match");
        assert_eq!(v["path"], "m/84'/0'/0'");
        assert_eq!(v["template"], "bip84");
        assert_eq!(v["account"], 0);
        assert_eq!(v["target_xpub_variant"], "zpub");
        assert_eq!(v["searched_count"], 140);
        assert_eq!(v["target_xpub_canonical"], "xpub6...");
    }

    #[test]
    fn xpub_search_envelope_no_match_omits_path_template_account() {
        // v0.29.0 SemVer-minor: NoMatch variant omits path/template/account
        // fields entirely (previously emitted as null). target_xpub_variant
        // remains in NoMatch variant and serializes as null when None.
        let env_no_match = XpubSearchEnvelope {
            schema_version: "1",
            body: XpubSearchJson::PathOfXpub(PathOfXpubResult::NoMatch {
                target_xpub_canonical: "xpub6...".to_string(),
                target_xpub_variant: None,
                searched_count: 7,
            }),
        };
        let v = serde_json::to_value(&env_no_match).expect("serialize");
        assert_eq!(v["result"], "no_match");
        // target_xpub_variant is None → serializes as null (still in NoMatch variant).
        assert!(
            v["target_xpub_variant"].is_null(),
            "None target_xpub_variant must serialize as null; got {:?}",
            v["target_xpub_variant"]
        );
        // v0.29.0 shape: path/template/account are absent (not null) on no_match.
        assert!(
            !v.as_object().unwrap().contains_key("path"),
            "NoMatch must NOT emit path key"
        );
        assert!(
            !v.as_object().unwrap().contains_key("account"),
            "NoMatch must NOT emit account key"
        );
        assert!(
            !v.as_object().unwrap().contains_key("template"),
            "NoMatch must NOT emit template key"
        );
    }
}
