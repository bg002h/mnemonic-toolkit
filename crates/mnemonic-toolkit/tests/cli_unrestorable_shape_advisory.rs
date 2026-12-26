//! C1 — bundle/import-wallet unrestorable-shape advisory cross-surface contract.
//!
//! `bundle` (and `import-wallet`) engrave a wire-faithful md1 card for descriptor
//! shapes that `restore --md1` then REFUSES to mechanically reconstruct. The
//! refusals are LOUD (not silent funds-loss — `restore` exits non-zero and the
//! card is a faithful backup), but the user got no warning at engrave time. This
//! advisory closes that gap with a NON-BLOCKING stderr note that fires IFF
//! restore would refuse, across the shapes:
//!   1. (REFUSED since md-codec 0.52.0, no card: sortedmulti() inside a
//!      combinator, not the sole wsh/sh child),
//!   2. a HARDENED use-site path anywhere (`/*h` wildcard or a hardened alt,
//!      baseline OR per-cosigner override): only `import-wallet` without `--json`
//!      has a line for it, as no card is made of it (`cli_no_cards_hardened.rs`),
//!   3. a TAPROOT (`tr`) root carrying per-cosigner use-site overrides (deferred).
//!
//! P2.4 UPDATE: non-taproot, non-hardened per-cosigner use-site overrides are now
//! RESTORABLE (faithful per-`@N` reconstruction) — the old blanket overrides
//! advisory was DROPPED, and a `shared_suffix`-style divergent card now bundles
//! WITHOUT an advisory and restores faithfully.
//!
//! Mirrors the v0.55.2 `older()` advisory (`cli_older_advisory.rs`). The CORE
//! correctness property is PARITY: every positive cell feeds ONE descriptor to
//! BOTH `bundle` (advisory fires, exit 0) AND `restore --md1` of the emitted card
//! (refusal) — proving the advisory predicate matches restore's refusal predicate.
//!
//! FOLLOWUP `bundle-unrestorable-shape-advisory`.

use assert_cmd::Command;
use serde_json::Value;

const C0: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const C1: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";
const C2: &str = "letter advice cage absurd amount doctor acoustic avoid letter advice cage above";

/// Surface-stable advisory prefix shared by all three shape messages.
const ADVISORY_PREFIX: &str = "advisory: restore --md1 cannot reconstruct";

fn bin() -> Command {
    // P3 6d: this helper is the file's only construction site, so the argv
    // override is applied here once rather than at every caller.
    let mut c = Command::cargo_bin("mnemonic").expect("binary built");
    c.arg("--allow-argv-secret");
    c
}

/// `bundle --descriptor <desc>` with two phrase-slots, `--json --no-engraving-card`.
/// Returns (exit-0 assert output, stdout string).
fn bundle_two_cosigner(descriptor: &str) -> assert_cmd::assert::Assert {
    bin()
        .args([
            "bundle",
            "--descriptor",
            descriptor,
            "--network",
            "mainnet",
            "--slot",
            &format!("@0.phrase={C0}"),
            "--slot",
            &format!("@1.phrase={C1}"),
            "--json",
            "--no-engraving-card",
        ])
        .assert()
}

/// `bundle --descriptor <desc>` with THREE phrase-slots (for non-NUMS taproot
/// shapes that carry an `@2`), `--json --no-engraving-card`.
fn bundle_three_cosigner(descriptor: &str) -> assert_cmd::assert::Assert {
    bin()
        .args([
            "bundle",
            "--descriptor",
            descriptor,
            "--network",
            "mainnet",
            "--slot",
            &format!("@0.phrase={C0}"),
            "--slot",
            &format!("@1.phrase={C1}"),
            "--slot",
            &format!("@2.phrase={C2}"),
            "--json",
            "--no-engraving-card",
        ])
        .assert()
}

/// Extract the md1 card array from a `bundle --json` stdout.
fn md1_cards(stdout: &[u8]) -> Vec<String> {
    let v: Value = serde_json::from_slice(stdout).expect("bundle --json valid JSON");
    v["md1"]
        .as_array()
        .expect("md1 array")
        .iter()
        .map(|x| x.as_str().unwrap().to_string())
        .collect()
}

/// Feed md1 cards to `restore --md1` and return the Assert (caller asserts).
fn restore_md1(cards: &[String]) -> assert_cmd::assert::Assert {
    let mut a = vec!["restore".to_string(), "--network".into(), "mainnet".into()];
    for c in cards {
        a.push("--md1".into());
        a.push(c.clone());
    }
    bin().args(&a).assert()
}

// ── Positive cells: advisory fires + non-blocking + restore-refuse parity ─────

/// Shape 1 — sortedmulti() inside a combinator. No card is made of it any more
/// (exit 2, md-codec 0.52.0), on either surface, and nothing calls a card a
/// backup above the refusal. `restore` of a card made before still refuses.
#[test]
fn shape1_sortedmulti_in_combinator_is_refused_and_restore_refuses() {
    const REFUSED: &str = "sortedmulti() is valid only as the sole child of sh() or wsh()";
    const OLD: &str = include_str!("fixtures/old_cards/tiered-recovery-0.113.1.json");
    let v: Value = serde_json::from_str(OLD).unwrap();
    let bundled = bundle_two_cosigner("wsh(or_d(pk(@1/*),sortedmulti(2,@0/*,@1/*)))").code(2);
    let imported = bin()
        .args(["import-wallet", "--format", "descriptor", "--blob", "-"])
        .args(["--network", "mainnet", "--json"])
        .write_stdin(v["descriptor"].as_str().unwrap())
        .assert()
        .code(2);
    for out in [&bundled, &imported] {
        let o = out.get_output();
        let stderr = String::from_utf8_lossy(&o.stderr);
        assert!(stderr.contains(REFUSED), "{stderr}");
        assert!(stderr.contains("so no card was made"), "{stderr}");
        assert!(stderr.contains("write multi() with the keys"), "{stderr}");
        assert!(!stderr.contains("faithful backup"), "{stderr}");
        assert!(o.stdout.is_empty(), "no card: {:?}", o.stdout);
    }
    let r = restore_md1(&md1_cards(OLD.as_bytes())).failure();
    let rerr = String::from_utf8_lossy(&r.get_output().stderr);
    assert!(
        rerr.contains("sole child") && rerr.contains("faithful backup"),
        "shape-1 restore must refuse loudly; got: {rerr}"
    );
}

/// Shape 3 (#26 FLIP) — a RESTORABLE taproot override `tr(NUMS,multi_a(...))`
/// with a DIVERGENT `@1` is now SILENT (no advisory) and restore SUCCEEDS
/// faithfully. The `restorable_taproot_override_card` carve-out drops the
/// advisory for this shape in lockstep with the narrowed restore guard
/// (advisory fires IFF restore refuses → silent here). PARITY.
#[test]
fn shape3_restorable_taproot_override_silent_and_restores() {
    let out = bundle_two_cosigner("tr(NUMS,multi_a(2,@0/<0;1>/*,@1/<2;3>/*))").code(4);
    let o = out.get_output();
    let stderr = String::from_utf8_lossy(&o.stderr);
    assert!(
        !stderr.contains(ADVISORY_PREFIX),
        "restorable taproot override must NOT fire the advisory; got: {stderr}"
    );
    let cards = md1_cards(&o.stdout);
    let r = restore_md1(&cards).success();
    let rout = String::from_utf8_lossy(&r.get_output().stdout);
    assert!(
        rout.contains("<2;3>/*"),
        "restore must reconstruct @1's divergent <2;3> suffix; got: {rout}"
    );
}

/// Shape 3b — a `tr(NUMS,sortedmulti_a)` override STAYS unrestorable: advisory
/// fires + restore refuses (leaf-tag gate; md-codec render gap). PARITY NEGATIVE.
#[test]
fn shape3b_taproot_sortedmulti_a_override_fires_and_restore_refuses() {
    let out = bundle_two_cosigner("tr(NUMS,sortedmulti_a(2,@0/<0;1>/*,@1/<2;3>/*))").code(4);
    let o = out.get_output();
    let stderr = String::from_utf8_lossy(&o.stderr);
    assert!(
        stderr.contains(ADVISORY_PREFIX) && stderr.contains("taproot"),
        "shape-3b advisory must fire on stderr; got: {stderr}"
    );
    let cards = md1_cards(&o.stdout);
    let r = restore_md1(&cards).failure();
    let rerr = String::from_utf8_lossy(&r.get_output().stderr);
    assert!(
        rerr.contains("taproot") && rerr.contains("restore-md1-taproot-use-site-override-arm"),
        "shape-3b restore must refuse loudly; got: {rerr}"
    );
}

/// Shape 3d — a NON-NUMS `tr(@0,multi_a(2,@1,@2))` override (real trunk key, D7
/// out of scope) STAYS unrestorable: advisory fires + restore refuses. PARITY
/// NEGATIVE.
#[test]
fn shape3d_non_nums_taproot_override_fires_and_restore_refuses() {
    let out = bundle_three_cosigner("tr(@0/*,multi_a(2,@1/<0;1>/*,@2/<2;3>/*))").code(4);
    let o = out.get_output();
    let stderr = String::from_utf8_lossy(&o.stderr);
    assert!(
        stderr.contains(ADVISORY_PREFIX) && stderr.contains("taproot"),
        "shape-3d advisory must fire on stderr; got: {stderr}"
    );
    let cards = md1_cards(&o.stdout);
    let r = restore_md1(&cards).failure();
    let rerr = String::from_utf8_lossy(&r.get_output().stderr);
    assert!(
        rerr.contains("taproot") && rerr.contains("restore-md1-taproot-use-site-override-arm"),
        "shape-3d restore must refuse loudly; got: {rerr}"
    );
}

/// P2.4 PARITY (the flip): a NON-taproot, non-hardened per-cosigner use-site
/// override card (`@0/<0;1>/*` vs DIVERGENT `@1/<2;3>/*`) is now RESTORABLE —
/// bundle fires NO advisory, and restore SUCCEEDS faithfully (the divergent
/// suffix survives). Proves the dropped overrides-advisory matches the narrowed
/// guard.
#[test]
fn nontaproot_nonhardened_override_no_advisory_and_restores() {
    let out = bundle_two_cosigner("wsh(multi(2,@0/<0;1>/*,@1/<2;3>/*))").code(4);
    let o = out.get_output();
    let stderr = String::from_utf8_lossy(&o.stderr);
    assert!(
        !stderr.contains(ADVISORY_PREFIX),
        "non-taproot non-hardened override must NOT fire the advisory; got: {stderr}"
    );
    // Parity: restore reconstructs it faithfully (exit 0) with the divergent suffix.
    let cards = md1_cards(&o.stdout);
    let r = restore_md1(&cards).success();
    let rout = String::from_utf8_lossy(&r.get_output().stdout);
    assert!(
        rout.contains("<2;3>/*"),
        "restore must reconstruct @1's divergent <2;3> suffix; got: {rout}"
    );
}

/// A template card's restore recipe is printed only where it works: followed as
/// printed it gives the wallet, and a shape that `restore` refuses has the
/// advisory and no recipe.
#[test]
fn a_template_card_has_a_restore_recipe_only_where_restore_takes_it() {
    for (descriptor, restorable) in [
        ("wsh(multi(2,@0/<0;1>/*,@1/<0;1>/*,@2/<0;1>/*))", true),
        ("wsh(multi(2,@0/<0;1>/*,@1/<2;3>/*,@2/<0;1>/*))", true),
        ("tr(NUMS,multi_a(2,@0/<0;1>/*,@1/<2;3>/*,@2/<0;1>/*))", true),
        ("tr(@0/<0;1>/*,multi_a(1,@1/<0;1>/*,@2/<0;1>/*))", true),
        ("tr(@0/<0;1>/*,multi_a(1,@1/<2;3>/*,@2/<0;1>/*))", false),
        (
            "tr(NUMS,sortedmulti_a(2,@0/<0;1>/*,@1/<2;3>/*,@2/<0;1>/*))",
            false,
        ),
    ] {
        let mut typed = descriptor.to_string();
        let mut run = bin();
        run.args(["bundle", "--network", "signet", "--md1-form", "template"]);
        let seeds = [(C0, "73c5da0a"), (C1, "b8688df1"), (C2, "28645006")];
        for (i, (phrase, fingerprint)) in seeds.iter().enumerate() {
            let origin = format!("[{fingerprint}/87h/1h/0h]@{i}/");
            typed = typed.replace(&format!("@{i}/"), &origin);
            run.args(["--slot", &format!("@{i}.phrase={phrase}")]);
        }
        run.args(["--descriptor", &typed, "--json"]);
        let out = run.output().unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(0), "{descriptor}: {err}");
        assert_eq!(err.contains(ADVISORY_PREFIX), !restorable, "{err}");
        assert!(err.contains("wallet-id (hex):"), "{descriptor}: {err}");

        let recipe = err
            .lines()
            .find_map(|l| l.trim().strip_prefix("restore with: "));
        assert_eq!(recipe.is_some(), restorable, "{descriptor}: {err}");
        assert_eq!(
            err.contains("Repeat --cosigner"),
            restorable,
            "{descriptor}: {err}"
        );

        // The printed command; where none is printed, the one it would be.
        let recipe = recipe.map_or_else(
            || {
                "restore --md1 <template> --cosigner @N=<mk1> --from phrase=- --network signet --origin m/87h/1h/0h"
                    .to_string()
            },
            |r| r.replace(['[', ']'], ""),
        );
        let cards: Value = serde_json::from_slice(&out.stdout).unwrap();
        let texts = |v: &Value| -> Vec<String> {
            let v = v.as_array().unwrap().iter();
            v.map(|s| s.as_str().unwrap().to_string()).collect()
        };
        let mut args = Vec::new();
        let mut words = recipe.split(' ').peekable();
        while let Some(word) = words.next() {
            match (word, words.peek().copied()) {
                ("--md1", Some("<template>")) => {
                    words.next();
                    for card in texts(&cards["md1"]) {
                        args.extend(["--md1".to_string(), card]);
                    }
                }
                ("--cosigner", Some("@N=<mk1>")) => {
                    words.next();
                    for i in [1, 2] {
                        for card in texts(&cards["mk1"][i]) {
                            args.extend(["--cosigner".to_string(), format!("@{i}={card}")]);
                        }
                    }
                }
                _ => args.push(word.to_string()),
            }
        }
        let restored = bin().args(&args).write_stdin(C0).output().unwrap();
        let rerr = String::from_utf8_lossy(&restored.stderr);
        let code = if restorable { 0 } else { 2 };
        assert_eq!(restored.status.code(), Some(code), "{args:?}: {rerr}");
        assert_eq!(restored.stdout.is_empty(), !restorable, "{rerr}");
    }
}

// ── import-wallet parity (the second engrave surface) ────────────────────────

/// import-wallet of a foreign (Bitcoin Core) wallet carrying a hardened wildcard
/// shows the wallet and says that no cards can be made of it.
#[test]
fn import_wallet_hardened_wildcard_fires_advisory() {
    // Two account xpubs from cli_bip388_policy_intake.rs (origin-annotated).
    let a = "xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX";
    let b = "xpub6DnEBNkSJKBYQmsbhS1sP9cNdtU5c9PLFGCjTJmxicxc13WB8zNNGQazabQpyFAGW5bV9tMko4uBxDxjUKL6dSAcx1tEbgEHtgSqyRsekh6";
    // Checksum ry7qflrd computed via `bitcoin-cli getdescriptorinfo` (Core v27).
    let desc = format!(
        "wsh(sortedmulti(2,[704c7836/48'/0'/0'/2']{a}/*h,[97139860/48'/0'/0'/2']{b}/*h))#ry7qflrd"
    );
    let envelope = format!(
        r#"{{"wallet_name":"x","descriptors":[{{"desc":"{desc}","active":true,"internal":false}}]}}"#
    );
    let out = bin()
        .args([
            "import-wallet",
            "--format",
            "bitcoin-core",
            "--blob",
            "-",
            "--network",
            "mainnet",
        ])
        .write_stdin(envelope)
        .assert()
        .success();
    let stderr = String::from_utf8_lossy(&out.get_output().stderr);
    assert!(
        stderr.contains(ADVISORY_PREFIX) && stderr.contains("hardened use-site path"),
        "import-wallet must surface the unrestorable-shape advisory; got: {stderr}"
    );
}

/// A `sortedmulti_a` leaf beside another leaf is named on every surface that
/// writes a keyed card: `bundle` with `@N` and `--slot`, `import-wallet`, and
/// `bundle --import-json` of what `import-wallet` printed. (`bundle` with a
/// whole descriptor: `cli_restore_taproot.rs`.)
#[test]
fn sortedmulti_a_in_a_tap_tree_fires_on_every_surface() {
    let fires = |surface: &str, stderr: &[u8]| {
        let stderr = String::from_utf8_lossy(stderr);
        assert!(
            stderr
                .lines()
                .any(|l| l.starts_with(ADVISORY_PREFIX) && l.contains("sortedmulti_a leaf beside")),
            "{surface}: {stderr}"
        );
    };
    let slots =
        bundle_three_cosigner("tr(NUMS,{sortedmulti_a(2,@0/<0;1>/*,@1/<0;1>/*),pk(@2/<0;1>/*)})")
            .code(4);
    fires("bundle @N --slot", &slots.get_output().stderr);

    // The account keys of C0, C1 and C2 at m/87'/0'/0'.
    let descriptor = "tr(50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0,\
        {sortedmulti_a(2,\
        [73c5da0a/87'/0'/0']xpub6DBjiYnc4ewKti13Q1L35bqdodw5z3VGJnf516B3icHrEGEUcCuCG5GVQDZtH8Xmsyt3Fs9YDNwLaqjUbbRidwXZ6sxufZcr4VqqzrXvicM/<0;1>/*,\
        [b8688df1/87'/0'/0']xpub6CbhrPzY2z7NcCGCGjLAJLq8iRyjUfwmdXQs66MxTVUReKqb9DpLnVJ5D1qpatZjUuPGTyxf5TYU1vA34YFE9FHB4TvfYmokYLVsyEFZFt9/<0;1>/*),\
        pk([28645006/87'/0'/0']xpub6DB7HNqw6CZojxN85NuFTPWZhi2FagSnexPS1rv3nYQhngkmdHgb7iebYvTFmFKKDA3ozf5yezDsCH6cXAw3WZijviSZtZC2hjHn2uazz4z/<0;1>/*)})";
    let imported = bin()
        .args(["import-wallet", "--format", "descriptor", "--blob", "-"])
        .args(["--network", "mainnet", "--json"])
        .write_stdin(descriptor)
        .assert()
        .success();
    fires("import-wallet", &imported.get_output().stderr);

    let bundled = bin()
        .args(["bundle", "--network", "mainnet", "--import-json", "-"])
        .args(["--json", "--no-engraving-card"])
        .write_stdin(imported.get_output().stdout.clone())
        .assert()
        .success();
    fires("bundle --import-json", &bundled.get_output().stderr);
}

// ── Clean negatives: NO false positives (the predicate-parity guard) ──────────

/// All THREE restorable sole-child sortedmulti positions must NOT fire (R0-r1 I1):
/// wsh(sortedmulti), sh(wsh(sortedmulti)), AND bare sh(sortedmulti) — each bundles
/// exit 0 with NO advisory, and restore exits 0 (faithful).
#[test]
fn sole_child_sortedmulti_no_advisory_and_restores() {
    for desc in [
        "wsh(sortedmulti(2,@0/*,@1/*))",
        "sh(wsh(sortedmulti(2,@0/*,@1/*)))",
        "sh(sortedmulti(2,@0/*,@1/*))",
    ] {
        let out = bundle_two_cosigner(desc).code(4);
        let o = out.get_output();
        let stderr = String::from_utf8_lossy(&o.stderr);
        assert!(
            !stderr.contains(ADVISORY_PREFIX),
            "sole-child `{desc}` must NOT fire the advisory; got: {stderr}"
        );
        // Parity: restore reconstructs it (exit 0).
        let cards = md1_cards(&o.stdout);
        restore_md1(&cards).success();
    }
}

/// `multi()` (a real miniscript Terminal, NOT sortedmulti) inside a combinator
/// restores fine → NO advisory (guards the shape-1 predicate against keying on
/// the wrong tag).
#[test]
fn multi_in_combinator_no_advisory() {
    let out = bundle_two_cosigner("wsh(or_d(pk(@1/*),multi(2,@0/*,@1/*)))").code(4);
    let stderr = String::from_utf8_lossy(&out.get_output().stderr);
    assert!(
        !stderr.contains(ADVISORY_PREFIX),
        "multi-in-combinator restores fine and must NOT fire; got: {stderr}"
    );
}

/// A shared-suffix multisig (one multipath for all cosigners, unhardened
/// wildcard) → NO advisory (shapes 2 and 3 both absent).
#[test]
fn shared_suffix_unhardened_no_advisory() {
    let out = bundle_two_cosigner("wsh(multi(2,@0/<0;1>/*,@1/<0;1>/*))").code(4);
    let stderr = String::from_utf8_lossy(&out.get_output().stderr);
    assert!(
        !stderr.contains(ADVISORY_PREFIX),
        "shared-suffix unhardened multisig must NOT fire; got: {stderr}"
    );
}

// ── --json stdout cleanliness ────────────────────────────────────────────────

/// The advisory is on stderr; the `--json` stdout payload never contains the
/// advisory text (mirror `cli_older_advisory.rs` invariant 4).
#[test]
fn json_stdout_clean_advisory_on_stderr() {
    let out = bundle_three_cosigner("tr(@0/*,multi_a(2,@1/<0;1>/*,@2/<2;3>/*))").code(4);
    let o = out.get_output();
    let stdout = String::from_utf8_lossy(&o.stdout);
    let stderr = String::from_utf8_lossy(&o.stderr);
    // stdout is valid JSON and carries NO advisory text.
    let _: Value = serde_json::from_slice(&o.stdout).expect("bundle --json valid JSON on stdout");
    assert!(
        !stdout.contains(ADVISORY_PREFIX),
        "advisory must NOT leak into stdout JSON; stdout: {stdout}"
    );
    assert!(
        stderr.contains(ADVISORY_PREFIX),
        "advisory must be on stderr under --json; stderr: {stderr}"
    );
}
