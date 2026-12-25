//! `tk-restore-cosigner-ignored`: `restore --cosigner` with no `--md1` read no
//! cosigner and printed the seed's own single-signature wallets.

use assert_cmd::Command;

const SEED: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const XPUB: &str = "tpubDC5FSnBiZDMmhiuCmWAYsLwgLYrrT9rAqvTySfuCCrgsWz8wxMXUS9Tb9iVMvcRbvFcAHGkMD5Kx8koh4GquNGNTfohfk7pgjhaPCdXpoba";

#[test]
fn restore_refuses_a_cosigner_without_the_wallet_card() {
    let from = format!("phrase={SEED}");
    let cosigner = format!("@1={XPUB}");
    for extra in [&[][..], &["--scheme", "bip84"], &["--json"]] {
        let out = Command::cargo_bin("mnemonic")
            .unwrap()
            .args(["--allow-argv-secret", "restore", "--network", "signet"])
            .args(["--from", &from, "--cosigner", &cosigner])
            .args(extra)
            .output()
            .unwrap();
        let stderr = String::from_utf8(out.stderr).unwrap();
        assert_eq!(out.status.code(), Some(64), "{stderr}");
        assert!(out.stdout.is_empty(), "a wallet was printed");
        assert!(
            stderr.contains("--cosigner") && stderr.contains("--md1"),
            "{stderr}"
        );
    }
}
