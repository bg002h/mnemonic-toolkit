//! Shared account parser and multisig origin types.

use crate::network::CliNetwork;
use bitcoin::bip32::{DerivationPath, Fingerprint, Xpub};
use clap::ValueEnum;

/// clap value parser for every `--account <N>` flag (bug hunt 2026-11-25
/// toolkit#6). A BIP-32 hardened account index is 31 bits, so `N` must be
/// below 2^31; a larger value used to reach `DerivationPath::from_str` in
/// `template.rs` and panic. Same bound as `xpub-search`'s account window.
pub fn parse_account_arg(s: &str) -> Result<u32, String> {
    let v: u32 = s.parse().map_err(|e| format!("{e}"))?;
    if v >= 0x8000_0000 {
        return Err(format!(
            "{v} is out of range: the account index must stay below 2147483648 (2^31): \
             BIP-32 hardened account indexes are 31 bits"
        ));
    }
    Ok(v)
}

/// Resolved cosigner input for the multisig builder.
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct CosignerSpec {
    pub xpub: Xpub,
    pub master_fingerprint: Fingerprint,
    /// `None` ⇒ use `--multisig-path-family` default for the cosigner.
    pub path: Option<DerivationPath>,
}

/// Path family for v0.2 multisig (SPEC §2.1.7). Default: `Bip87`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Default)]
#[allow(dead_code)]
pub enum MultisigPathFamily {
    Bip48,
    #[default]
    Bip87,
}

#[allow(dead_code)]
impl MultisigPathFamily {
    pub fn human_name(&self) -> &'static str {
        match self {
            MultisigPathFamily::Bip48 => "bip48",
            MultisigPathFamily::Bip87 => "bip87",
        }
    }

    /// Default origin path for this (family, network, account, script_type)
    /// per SPEC §4.2 (BIP-87: `m/87'/<coin>'/<account>'`; BIP-48:
    /// `m/48'/<coin>'/<account>'/<script_type>'`).
    ///
    /// `script_type` is the BIP-48 script-type component (1' = sh-wsh,
    /// 2' = wsh, 3' = tr-multi-a). Ignored for BIP-87.
    pub fn default_origin_path(
        &self,
        network: CliNetwork,
        account: u32,
        script_type: u32,
    ) -> String {
        match self {
            MultisigPathFamily::Bip87 => {
                format!("m/87'/{}'/{}'", network.coin_type(), account)
            }
            MultisigPathFamily::Bip48 => format!(
                "m/48'/{}'/{}'/{}'",
                network.coin_type(),
                account,
                script_type,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multisig_path_family_default_origin_path_strings() {
        assert_eq!(
            MultisigPathFamily::Bip87.default_origin_path(CliNetwork::Mainnet, 0, 2),
            "m/87'/0'/0'"
        );
        assert_eq!(
            MultisigPathFamily::Bip48.default_origin_path(CliNetwork::Testnet, 5, 2),
            "m/48'/1'/5'/2'"
        );
        assert_eq!(MultisigPathFamily::default(), MultisigPathFamily::Bip87);
    }
}
