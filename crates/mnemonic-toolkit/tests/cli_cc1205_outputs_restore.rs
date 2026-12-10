//! FIX_cc1205_tk_outputs_restore stage A rows (Codex constellation audit 12-05).
//! Test data: BIP-39 test vectors only (`abandon ... about`, `abandon x23 surface`), the
//! BIP-173 example address. No real keys.
use assert_cmd::Command;

const PHRASE_A: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
/// 23x `abandon` + `surface`: valid English, and every word is also a French word.
const AMBIGUOUS: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon surface";
/// The 24-word all-zero-entropy phrase (AMBIGUOUS XOR AMBIGUOUS).
const ZERO_24: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon art";
/// A valid mainnet address (BIP-173 example) that is NOT in the abandon wallet.
const FOREIGN_ADDR: &str = "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4";
const SEARCH_REFUSAL: &str = "error: --search-address requires a keyless multisig template md1\n";

fn mnemonic() -> Command {
    let mut c = Command::cargo_bin("mnemonic").unwrap();
    c.arg("--allow-argv-secret");
    c
}

// ---------------- row 1 and tk-json-out-clobber ----------------
#[cfg(unix)]
fn split_args(which: &str, out: &std::path::Path) -> Vec<String> {
    let o = out.to_str().unwrap().to_string();
    let p = format!("phrase={PHRASE_A}");
    let v: Vec<&str> = match which {
        "seed-xor" => vec![
            "seed-xor",
            "split",
            "--from",
            &p,
            "--shares",
            "2",
            "--deterministic-from-master",
            "--json-out",
            &o,
        ],
        _ => vec![
            "slip39",
            "split",
            "--from",
            &p,
            "--group-threshold",
            "1",
            "--group",
            "3,2",
            "--json-out",
            &o,
        ],
    };
    v.into_iter().map(String::from).collect()
}

/// Run with umask 022 so the mode assertion does not depend on the harness.
#[cfg(unix)]
fn run_umask022(args: &[String]) -> std::process::Output {
    let bin = assert_cmd::cargo::cargo_bin("mnemonic");
    std::process::Command::new("sh")
        .arg("-c")
        .arg("umask 022; exec \"$0\" --allow-argv-secret \"$@\"")
        .arg(bin)
        .args(args)
        .output()
        .unwrap()
}

#[cfg(unix)]
fn assert_new_file_owner_only(which: &str) {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("shares.json");
    let o = run_umask022(&split_args(which, &p));
    let err = String::from_utf8_lossy(&o.stderr).to_string();
    assert_eq!(o.status.code(), Some(0), "{which}: {err}");
    let mode = std::fs::metadata(&p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "{which}: new --json-out file mode {mode:o}");
    assert!(
        !err.contains("--json-out"),
        "{which}: no --json-out advisory expected: {err}"
    );
    let body: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
    assert_eq!(body["operation"], "split");
}

#[cfg(unix)]
fn assert_refused_kept(which: &str, named: &std::path::Path, kept: &std::path::Path, marker: &str) {
    let o = run_umask022(&split_args(which, named));
    let err = String::from_utf8_lossy(&o.stderr).to_string();
    assert_eq!(o.status.code(), Some(32), "{which}: exit; stderr: {err}");
    // FIX_stdio_contract D4.2: the refusal names the flag, never the path.
    let want = "error: the --json-out file already exists; refusing to overwrite it (name a new file, or remove the old one first)\n";
    assert!(err.ends_with(want), "{which}: refusal text; stderr: {err}");
    assert!(
        o.stdout.is_empty(),
        "{which}: no share may reach stdout on a refusal"
    );
    assert_eq!(
        std::fs::read_to_string(kept).unwrap(),
        marker,
        "{which}: bytes changed"
    );
}

#[cfg(unix)]
#[test]
fn cc1205_tk_r1_split_json_out_mode_seed_xor_new_file_owner_only() {
    assert_new_file_owner_only("seed-xor");
}
#[cfg(unix)]
#[test]
fn cc1205_tk_r1_slip39_json_out_mode_new_file_owner_only() {
    assert_new_file_owner_only("slip39");
}

#[cfg(unix)]
fn existing_file(which: &str) {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("backup.json");
    std::fs::write(&p, "MARKER-OLD-BACKUP").unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o640)).unwrap();
    assert_refused_kept(which, &p, &p, "MARKER-OLD-BACKUP");
    let mode = std::fs::metadata(&p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o640, "{which}: mode of the existing file changed");
    assert_eq!(
        std::fs::read_dir(dir.path()).unwrap().count(),
        1,
        "{which}: temp file left"
    );
}
#[cfg(unix)]
#[test]
fn tk_json_out_clobber_seed_xor_existing_file_refused() {
    existing_file("seed-xor");
}
#[cfg(unix)]
#[test]
fn tk_json_out_clobber_slip39_existing_file_refused() {
    existing_file("slip39");
}

#[cfg(unix)]
fn live_symlink(which: &str) {
    let dir = tempfile::tempdir().unwrap();
    let victim = dir.path().join("victim.txt");
    std::fs::write(&victim, "MARKER-VICTIM").unwrap();
    let link = dir.path().join("link.json");
    std::os::unix::fs::symlink(&victim, &link).unwrap();
    assert_refused_kept(which, &link, &victim, "MARKER-VICTIM");
}
#[cfg(unix)]
#[test]
fn tk_json_out_clobber_seed_xor_symlink_refused() {
    live_symlink("seed-xor");
}
#[cfg(unix)]
#[test]
fn tk_json_out_clobber_slip39_symlink_refused() {
    live_symlink("slip39");
}

#[cfg(unix)]
fn dangling_symlink(which: &str) {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("absent.txt");
    let link = dir.path().join("dangling.json");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    let o = run_umask022(&split_args(which, &link));
    let err = String::from_utf8_lossy(&o.stderr).to_string();
    assert_eq!(o.status.code(), Some(32), "{which}: exit; stderr: {err}");
    assert!(
        err.contains("already exists; refusing to overwrite it"),
        "{which}: {err}"
    );
    assert!(
        !target.exists(),
        "{which}: the dangling link's target was created"
    );
}
#[cfg(unix)]
#[test]
fn tk_json_out_clobber_seed_xor_dangling_symlink_refused() {
    dangling_symlink("seed-xor");
}
#[cfg(unix)]
#[test]
fn tk_json_out_clobber_slip39_dangling_symlink_refused() {
    dangling_symlink("slip39");
}

#[cfg(unix)]
fn hard_link(which: &str) {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let orig = dir.path().join("orig.txt");
    std::fs::write(&orig, "MARKER-LINKED").unwrap();
    std::fs::set_permissions(&orig, std::fs::Permissions::from_mode(0o644)).unwrap();
    let other = dir.path().join("other.json");
    std::fs::hard_link(&orig, &other).unwrap();
    assert_refused_kept(which, &other, &orig, "MARKER-LINKED");
    let mode = std::fs::metadata(&orig).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o644, "{which}: mode of the linked file changed");
}
#[cfg(unix)]
#[test]
fn tk_json_out_clobber_seed_xor_hard_link_refused() {
    hard_link("seed-xor");
}
#[cfg(unix)]
#[test]
fn tk_json_out_clobber_slip39_hard_link_refused() {
    hard_link("slip39");
}

#[cfg(target_os = "linux")]
#[test]
fn tk_json_out_clobber_seed_xor_dev_stdout_refused() {
    let o = run_umask022(&split_args("seed-xor", std::path::Path::new("/dev/stdout")));
    let err = String::from_utf8_lossy(&o.stderr).to_string();
    assert_eq!(o.status.code(), Some(32), "stderr: {err}");
    assert!(
        err.contains("error: --json-out /dev/stdout: "),
        "stderr: {err}"
    );
}

// ---------------- row 3 ----------------
fn template_md1_chunked(template: &str) -> Vec<String> {
    let out = mnemonic()
        .args([
            "bundle",
            "--scheme",
            template,
            "--network",
            "mainnet",
            "--md1-form",
            "template",
            "--account",
            "0",
            "--group-size",
            "0",
            "--slot",
            &format!("@0.phrase={PHRASE_A}"),
        ])
        .assert()
        .success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    let mut md1 = Vec::new();
    let mut in_md1 = false;
    for line in stdout.lines() {
        if line.starts_with("# md1") {
            in_md1 = true;
            continue;
        }
        if line.starts_with('#') {
            in_md1 = false;
            continue;
        }
        let t = line.trim();
        if t.is_empty() {
            in_md1 = false;
            continue;
        }
        if in_md1 {
            md1.push(t.to_string());
        }
    }
    md1
}
fn nonchunked(chunked: &[String]) -> String {
    let refs: Vec<&str> = chunked.iter().map(String::as_str).collect();
    let d = md_codec::chunk::reassemble(&refs).unwrap();
    md_codec::encode_md1_string(&d).unwrap()
}
fn restore_with(md1: &[String]) -> std::process::Output {
    let mut a = vec![
        "restore".to_string(),
        "--from".into(),
        format!("phrase={PHRASE_A}"),
        "--network".into(),
        "mainnet".into(),
        "--account".into(),
        "0".into(),
    ];
    for m in md1 {
        a.push("--md1".into());
        a.push(m.clone());
    }
    mnemonic().args(&a).output().unwrap()
}
#[test]
fn cc1205_tk_restore_compact_md1_singlesig_matches_chunked() {
    for template in ["bip44", "bip84", "bip86"] {
        let chunked = template_md1_chunked(template);
        let compact = nonchunked(&chunked);
        assert!(!compact.contains('\n'));
        let a = restore_with(&chunked);
        assert_eq!(
            a.status.code(),
            Some(0),
            "{template} chunked: {}",
            String::from_utf8_lossy(&a.stderr)
        );
        let b = restore_with(&[compact]);
        let err = String::from_utf8_lossy(&b.stderr).to_string();
        assert_eq!(
            b.status.code(),
            Some(0),
            "{template} compact restore: {err}"
        );
        assert_eq!(
            b.stdout, a.stdout,
            "{template}: compact restore stdout differs"
        );
        assert_eq!(
            b.stderr, a.stderr,
            "{template}: compact restore stderr differs"
        );
    }
}

// ---------------- row 4 ----------------
fn bundle_cards(template_form: bool) -> Vec<(String, Vec<String>)> {
    let slot = format!("@0.phrase={PHRASE_A}");
    let mut a = vec![
        "bundle",
        "--scheme",
        "bip84",
        "--network",
        "mainnet",
        "--account",
        "0",
        "--group-size",
        "0",
        "--slot",
        &slot,
    ];
    if template_form {
        a.extend(["--md1-form", "template"]);
    }
    let out = mnemonic().args(&a).assert().success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    let mut res: Vec<(String, Vec<String>)> = Vec::new();
    let mut cur: Option<usize> = None;
    for line in stdout.lines() {
        if let Some(rest) = line.strip_prefix("# ") {
            let tag = rest.split_whitespace().next().unwrap_or("").to_string();
            if matches!(tag.as_str(), "ms1" | "mk1" | "md1") {
                res.push((tag, vec![]));
                cur = Some(res.len() - 1);
            } else {
                cur = None;
            }
            continue;
        }
        let t = line.trim();
        if t.is_empty() {
            cur = None;
            continue;
        }
        if let Some(i) = cur {
            res[i].1.push(t.to_string());
        }
    }
    res
}
fn assert_search_refused(o: std::process::Output, what: &str) {
    let err = String::from_utf8_lossy(&o.stderr).to_string();
    assert_eq!(
        o.status.code(),
        Some(64),
        "{what}: exit; stdout: {}; stderr: {err}",
        String::from_utf8_lossy(&o.stdout)
    );
    assert!(
        err.ends_with(SEARCH_REFUSAL),
        "{what}: refusal text; stderr: {err}"
    );
    assert!(o.stdout.is_empty(), "{what}: stdout must be empty");
}
#[test]
fn cc1205_tk_search_address_unused_seed_only_restore() {
    let o = mnemonic()
        .args([
            "restore",
            "--from",
            &format!("phrase={PHRASE_A}"),
            "--scheme",
            "bip84",
            "--network",
            "mainnet",
            "--account",
            "0",
            "--search-address",
            FOREIGN_ADDR,
        ])
        .output()
        .unwrap();
    assert_search_refused(o, "seed-only restore");
}
#[test]
fn cc1205_tk_search_address_unused_singlesig_template_restore() {
    let mut a = vec![
        "restore".to_string(),
        "--from".into(),
        format!("phrase={PHRASE_A}"),
        "--network".into(),
        "mainnet".into(),
        "--account".into(),
        "0".into(),
        "--search-address".into(),
        FOREIGN_ADDR.into(),
    ];
    for (tag, v) in bundle_cards(true) {
        if tag == "md1" {
            for m in v {
                a.push("--md1".into());
                a.push(m);
            }
        }
    }
    assert_search_refused(
        mnemonic().args(&a).output().unwrap(),
        "single-sig template restore",
    );
}
#[test]
fn cc1205_tk_search_address_unused_keyed_policy_restore() {
    let mut a = vec![
        "restore".to_string(),
        "--network".into(),
        "mainnet".into(),
        "--search-address".into(),
        FOREIGN_ADDR.into(),
    ];
    for (tag, v) in bundle_cards(false) {
        if tag == "md1" {
            for m in v {
                a.push("--md1".into());
                a.push(m);
            }
        }
    }
    assert_search_refused(
        mnemonic().args(&a).output().unwrap(),
        "keyed-policy restore",
    );
}
#[test]
fn cc1205_tk_search_address_unused_keyed_verify_bundle() {
    let mut a = vec![
        "verify-bundle".to_string(),
        "--network".into(),
        "mainnet".into(),
        "--account".into(),
        "0".into(),
        "--slot".into(),
        format!("@0.phrase={PHRASE_A}"),
        "--scheme".into(),
        "bip84".into(),
        "--search-address".into(),
        FOREIGN_ADDR.into(),
    ];
    for (tag, v) in bundle_cards(false) {
        for m in v {
            if m.is_empty() {
                continue;
            }
            a.push(format!("--{tag}"));
            a.push(m);
        }
    }
    assert_search_refused(mnemonic().args(&a).output().unwrap(), "keyed verify-bundle");
}
#[test]
fn cc1205_tk_search_address_unused_singlesig_template_verify_bundle() {
    let mut a = vec![
        "verify-bundle".to_string(),
        "--network".into(),
        "mainnet".into(),
        "--account".into(),
        "0".into(),
        "--slot".into(),
        format!("@0.phrase={PHRASE_A}"),
        "--search-address".into(),
        FOREIGN_ADDR.into(),
    ];
    for (tag, v) in bundle_cards(true) {
        for m in v {
            if m.is_empty() {
                continue;
            }
            a.push(format!("--{tag}"));
            a.push(m);
        }
    }
    assert_search_refused(
        mnemonic().args(&a).output().unwrap(),
        "template verify-bundle",
    );
}

// ---------------- row 6 ----------------
fn assert_no_panic_ok(args: &[&str], what: &str) -> String {
    let o = mnemonic().args(args).output().unwrap();
    let err = String::from_utf8_lossy(&o.stderr).to_string();
    assert_eq!(o.status.code(), Some(0), "{what}: {err}");
    String::from_utf8(o.stdout).unwrap()
}
#[test]
fn cc1205_tk_split_ambiguous_lang_panic_ms_shares_split() {
    let p = format!("phrase={AMBIGUOUS}");
    assert_no_panic_ok(
        &[
            "ms-shares",
            "split",
            "--from",
            &p,
            "--threshold",
            "2",
            "--shares",
            "3",
            "--language",
            "english",
        ],
        "ms-shares split",
    );
}
#[test]
fn cc1205_tk_split_ambiguous_lang_panic_slip39_split() {
    let p = format!("phrase={AMBIGUOUS}");
    assert_no_panic_ok(
        &[
            "slip39",
            "split",
            "--from",
            &p,
            "--group-threshold",
            "1",
            "--group",
            "3,2",
            "--language",
            "english",
        ],
        "slip39 split",
    );
}
#[test]
fn cc1205_tk_split_ambiguous_lang_panic_seed_xor_split() {
    let p = format!("phrase={AMBIGUOUS}");
    assert_no_panic_ok(
        &[
            "seed-xor",
            "split",
            "--from",
            &p,
            "--shares",
            "2",
            "--language",
            "english",
        ],
        "seed-xor split",
    );
}
#[test]
fn cc1205_tk_split_ambiguous_lang_panic_seed_xor_combine() {
    let p = format!("phrase={AMBIGUOUS}");
    let out = assert_no_panic_ok(
        &[
            "seed-xor",
            "combine",
            "--shares",
            "2",
            "--share",
            &p,
            "--share",
            &p,
            "--language",
            "english",
        ],
        "seed-xor combine",
    );
    assert_eq!(out, format!("{ZERO_24}\n"));
}

// ---------------- R9 durability: the directory sync (FIX section 2 rule 2) ----------------
#[cfg(unix)]
#[test]
fn dir_sync_failure_is_t2_and_keeps_the_published_file() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path().join("w");
    std::fs::create_dir(&d).unwrap();
    std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o300)).unwrap();
    let readable = std::fs::File::open(&d).is_ok(); // root ignores the mode: nothing to test
    let p = d.join("shares.json");
    let o = run_umask022(&split_args("seed-xor", &p));
    std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o700)).unwrap();
    if readable {
        return;
    }
    let err = String::from_utf8_lossy(&o.stderr).to_string();
    assert_eq!(o.status.code(), Some(32), "stderr: {err}");
    assert!(
        err.contains(&format!("error: --json-out {}: ", p.display())),
        "stderr: {err}"
    );
    assert!(o.stdout.is_empty(), "no share may reach stdout");
    let body: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
    assert_eq!(body["operation"], "split");
}

// ---------------- row 4, decode-error-first placement (FIX section 2 rule 5) ----------------
#[test]
fn cc1205_tk_search_address_undecoded_md1_reports_decode_error_restore() {
    let o = mnemonic()
        .args([
            "restore",
            "--network",
            "mainnet",
            "--md1",
            "md1notacard",
            "--search-address",
            FOREIGN_ADDR,
        ])
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&o.stderr).to_string();
    assert_eq!(o.status.code(), Some(2), "stderr: {err}");
    assert!(err.contains("--md1 decode:"), "decode error first: {err}");
    assert!(!err.contains("--search-address"), "no refusal: {err}");
}
#[test]
fn cc1205_tk_search_address_undecoded_md1_reports_decode_error_verify_bundle() {
    let mut a = vec![
        "verify-bundle".to_string(),
        "--network".into(),
        "mainnet".into(),
        "--account".into(),
        "0".into(),
        "--scheme".into(),
        "bip84".into(),
        "--slot".into(),
        format!("@0.phrase={PHRASE_A}"),
        "--md1".into(),
        "md1notacard".into(),
        "--search-address".into(),
        FOREIGN_ADDR.into(),
    ];
    for (tag, v) in bundle_cards(false) {
        if tag == "mk1" {
            for m in v {
                a.push("--mk1".into());
                a.push(m);
            }
        }
    }
    let o = mnemonic().args(&a).output().unwrap();
    let err = String::from_utf8_lossy(&o.stderr).to_string();
    let out = String::from_utf8_lossy(&o.stdout).to_string();
    assert_eq!(o.status.code(), Some(2), "stderr: {err}");
    assert!(
        out.contains("md1_decode: fail"),
        "decode verdict first: {out}"
    );
    assert!(!err.contains("--search-address"), "no refusal: {err}");
}

// ---------------- stage B: ms#1-tk (ms-codec 0.7.1) ----------------
/// Every payload symbol of a distributed DEFINING share (the first share of a K-of-K set,
/// which is a CSPRNG filler share) takes all 32 values over 800 draws, for K 2..9 and every
/// secret length. Codex32 data part: threshold (1) + id (4) + index (1) + payload + checksum (13).
#[test]
fn cc1205_ms1_tk_share_one_bit_filler_symbols_uniform() {
    const DRAWS: usize = 800;
    let mut misses = Vec::new();
    for k in 2u8..=9 {
        for len in [16usize, 20, 24, 28, 32] {
            let payload = ms_codec::Payload::Entr(vec![0u8; len]);
            let threshold = ms_codec::Threshold::new(k).unwrap();
            let mut seen: Vec<u32> = Vec::new();
            for _ in 0..DRAWS {
                let shares =
                    ms_codec::encode_shares(ms_codec::Tag::ENTR, threshold, k as usize, &payload)
                        .unwrap();
                let s = shares[0].to_lowercase();
                let data = &s[s.rfind('1').unwrap() + 1..];
                let payload_syms = &data[6..data.len() - 13];
                if seen.is_empty() {
                    seen = vec![0u32; payload_syms.len()];
                }
                for (i, c) in payload_syms.chars().enumerate() {
                    let v = "qpzry9x8gf2tvdw0s3jn54khce6mua7l".find(c).unwrap();
                    seen[i] |= 1 << v;
                }
            }
            for (i, m) in seen.iter().enumerate() {
                if *m != u32::MAX {
                    misses.push(format!(
                        "K={k} len={len} symbol {i}: {} of 32 values",
                        m.count_ones()
                    ));
                }
            }
        }
    }
    assert!(
        misses.is_empty(),
        "filler symbols not uniform:\n{}",
        misses.join("\n")
    );
}

// ---------------- stage B: row 5 (mk-codec 0.6.0) ----------------
/// Public legacy card (mnemonic-key crates/mk-cli/tests/keycard_validation.rs): a depth-0 key
/// with parent fingerprint 01010101, which mk-codec 0.6.0 `KeyCard::validate` refuses.
const LEGACY_I8: [&str; 2] = [
    "mk1qpeffzpqqqqaatd7allqqpp4sl8szqgpqyqszqgpqyqszqgpqyqszqgpqyqszqgpqyqszqgpqyqszqgpqyqszqnehen8u5yagl2mw0p43h3j",
    "mk1qpeffzppl8wthtz45p3ftn58pvrs9xlumvkuu2xet8egzkcklqte3jjj9mtsugd0x98xyvntv",
];
fn flip_at(s: &str, pos: usize) -> String {
    const ALPHABET: &str = "qpzry9x8gf2tvdw0s3jn54khce6mua7l";
    let sep = s.rfind('1').unwrap();
    let (prefix, rest) = s.split_at(sep + 1);
    let mut chars: Vec<char> = rest.chars().collect();
    let idx = ALPHABET.find(chars[pos]).unwrap();
    chars[pos] = ALPHABET.chars().nth((idx + 1) % 32).unwrap();
    let mut out = String::from(prefix);
    out.extend(chars);
    out
}
fn repair_mk1(a: &str, b: &str) -> (Option<i32>, String) {
    let o = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["repair", "--mk1", a, "--mk1", b])
        .output()
        .unwrap();
    (o.status.code(), String::from_utf8(o.stderr).unwrap())
}
#[test]
fn cc1205_tk_repair_mk1_invalid_card_clean() {
    let (code, err) = repair_mk1(LEGACY_I8[0], LEGACY_I8[1]);
    assert_eq!(code, Some(2), "stderr: {err}");
    assert!(
        err.contains("repair: error: this card is invalid ("),
        "stderr: {err}"
    );
    assert!(err.contains("); it is read as written"), "stderr: {err}");
}
#[test]
fn cc1205_tk_repair_mk1_invalid_card_corrected() {
    let (code, err) = repair_mk1(LEGACY_I8[0], &flip_at(LEGACY_I8[1], 20));
    assert_eq!(code, Some(18), "stderr: {err}");
    assert!(
        err.contains("repair: error: this card is invalid ("),
        "stderr: {err}"
    );
}
#[test]
fn cc1205_tk_repair_mk1_invalid_card_json() {
    let o = Command::cargo_bin("mnemonic")
        .unwrap()
        .args([
            "repair",
            "--mk1",
            LEGACY_I8[0],
            "--mk1",
            LEGACY_I8[1],
            "--json",
        ])
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(2), "stderr: {err}");
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    let nac = &v["not_a_card"];
    let kind = if nac.is_array() {
        &nac[0]["kind"]
    } else {
        &nac["kind"]
    };
    assert_eq!(kind, "invalid_card", "{v}");
}

// ---------------- stage B: mk-codec 0.6.0 refusals through public verbs (R10 (b), (c)) ----------------
const MASTER_XPUB: &str = "xpub661MyMwAqRbcEZVB4dScxMAdx6d4nFc9nvyvH3v4gJL378CSRZiYmhRoP7mBy6gSPSCYk6SzXPTf3ND1cZAceL7SfJ1Z3GC8vBgp2epUt13";
/// Depth 1, parent fingerprint 3442193e.
const DEPTH1_XPUB: &str = "xpub68Gmy5EdvgibQVfPdqkBBCHxA5htiqg55crXYuXoQRKfDBFA1WEjWgP6LHhwBZeNK1VTsfTFUHCdrfp1bgwQ9xv5ski8PX9rL2dZXvgGDnw";

fn bundle_descriptor(desc: &str) -> (Option<i32>, String) {
    let o = mnemonic()
        .args(["bundle", "--network", "mainnet", "--descriptor", desc])
        .output()
        .unwrap();
    (o.status.code(), String::from_utf8(o.stderr).unwrap())
}

#[test]
fn cc1205_tk_mk_codec_060_master_fingerprint_mismatch_refused() {
    let (code, err) =
        bundle_descriptor(&format!("wpkh([deadbeef/84h/0h/0h]{MASTER_XPUB}/<0;1>/*)"));
    assert_eq!(code, Some(2), "stderr: {err}");
    assert!(
        err.contains("error: mk1 invalid card: origin fingerprint deadbeef is not the depth-0 key's own fingerprint 41d63b50"),
        "stderr: {err}"
    );
}

#[test]
fn cc1205_tk_mk_codec_060_origin_parent_fingerprint_mismatch_refused() {
    let (code, err) =
        bundle_descriptor(&format!("wpkh([deadbeef/84h/0h/0h]{DEPTH1_XPUB}/<0;1>/*)"));
    assert_eq!(code, Some(2), "stderr: {err}");
    assert!(
        err.contains("error: mk1 invalid card: origin fingerprint deadbeef is not the depth-1 key's parent fingerprint 3442193e; at depth 1 the parent is the master"),
        "stderr: {err}"
    );
}

#[test]
fn cc1205_tk_mk_codec_060_master_parent_fingerprint_nonzero_refused() {
    use bitcoin::base58;
    let mut raw = base58::decode_check(MASTER_XPUB).unwrap();
    raw[5..9].copy_from_slice(&[1, 1, 1, 1]);
    let bad = base58::encode_check(&raw);
    let (code, err) = bundle_descriptor(&format!("wpkh([41d63b50/84h/0h/0h]{bad}/<0;1>/*)"));
    assert_eq!(code, Some(2), "stderr: {err}");
    assert!(
        err.contains("depth-0 key has parent fingerprint 01010101; BIP 32 requires 00000000 for a master key"),
        "stderr: {err}"
    );
}

// ---------------- review tk-b-s1 C1: a Word Card of a legacy mk1 card still decodes ----------------
fn word_card_words(args: &[&str]) -> Vec<Vec<String>> {
    let o = mnemonic()
        .arg("word-card")
        .args(args)
        .arg("--json")
        .output()
        .unwrap();
    // 0 for a valid card; 2 (warned, still printed) for a legacy invalid one.
    assert!(
        matches!(o.status.code(), Some(0) | Some(2)),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    v["cards"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            c["words"]
                .as_array()
                .unwrap()
                .iter()
                .map(|w| w.as_str().unwrap().to_string())
                .collect()
        })
        .collect()
}
#[test]
fn cc1205_tk_word_card_decodes_a_legacy_invalid_mk1() {
    let legacy = mk_codec::decode(&LEGACY_I8).unwrap();
    assert!(
        legacy.validate().is_err(),
        "fixture must be a legacy invalid card"
    );
    let cards = word_card_words(&["--from", &LEGACY_I8.join(" ")]);
    let o = mnemonic()
        .args(["word-card", "--decode"])
        .args(&cards[0])
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    let out = String::from_utf8(o.stdout).unwrap();
    assert_eq!(o.status.code(), Some(2), "stderr: {err}");
    assert!(out.contains(&format!("xpub: {}", legacy.xpub)), "{out}");
    let mk1: Vec<&str> = out
        .lines()
        .filter_map(|l| l.strip_prefix("mk1: "))
        .collect();
    assert_eq!(mk_codec::decode(&mk1).unwrap(), legacy, "{out}");
    assert!(
        err.contains("word-card: warning: this card is invalid ("),
        "stderr: {err}"
    );
}
#[test]
fn cc1205_tk_word_card_raid_recovers_a_lost_legacy_invalid_plate() {
    let legacy = mk_codec::decode(&LEGACY_I8).unwrap();
    let cards = word_card_words(&[
        "--raid",
        "1",
        "--from",
        &LEGACY_I8.join(" "),
        "--from",
        &LEGACY_I8.join(" "),
    ]);
    // Plate 0 is lost; plates 1 (data) and 2 (parity) survive.
    let o = mnemonic()
        .args(["word-card", "--decode", "--decode-plate"])
        .arg(cards[1].join(" "))
        .arg("--decode-plate")
        .arg(cards[2].join(" "))
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    let out = String::from_utf8(o.stdout).unwrap();
    assert_eq!(o.status.code(), Some(2), "stderr: {err}");
    assert!(
        out.contains(&format!("[0 *recovered] xpub: {}", legacy.xpub)),
        "{out}"
    );
    assert!(
        err.contains("word-card: warning: plate 0: this card is invalid ("),
        "stderr: {err}"
    );
}

// ---------------- fold of review tk-b-s1 C1 (Brian 12-06): `word-card --from` of a legacy mk1 warns ----------------
#[test]
fn cc1205_tk_word_card_from_a_legacy_invalid_mk1_warns() {
    let o = mnemonic()
        .args(["word-card", "--from", &LEGACY_I8.join(" "), "--json"])
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(2), "stderr: {err}");
    // The card is still transcribed: the words decode back to the legacy card.
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["cards"].as_array().unwrap().len(), 1, "{v}");
    assert!(
        err.contains("word-card: warning: this card is invalid ("),
        "stderr: {err}"
    );
    assert!(err.contains("; it is read as written"), "stderr: {err}");
}
#[test]
fn cc1205_tk_word_card_raid_from_a_legacy_invalid_mk1_warns() {
    let o = mnemonic()
        .args([
            "word-card",
            "--raid",
            "1",
            "--from",
            &LEGACY_I8.join(" "),
            "--from",
            &LEGACY_I8.join(" "),
        ])
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(2), "stderr: {err}");
    assert!(!o.stdout.is_empty());
    assert!(
        err.contains("word-card: warning: plate 0: this card is invalid ("),
        "stderr: {err}"
    );
    assert!(
        err.contains("word-card: warning: plate 1: this card is invalid ("),
        "stderr: {err}"
    );
}

// ---------------- fold of review tk-b-s1 C1 (Brian 12-06): the minting refusal says the remedy ----------------
#[test]
fn cc1205_tk_mk_codec_060_master_fingerprint_mismatch_refusal_names_the_remedy() {
    let (code, err) =
        bundle_descriptor(&format!("wpkh([deadbeef/84h/0h/0h]{MASTER_XPUB}/<0;1>/*)"));
    assert_eq!(code, Some(2), "stderr: {err}");
    assert!(
        err.contains("error: mk1 invalid card: origin fingerprint deadbeef is not the depth-0 key's own fingerprint 41d63b50. Leave the origin fingerprint out with --privacy-preserving, or give the key's own: 41d63b50\n"),
        "stderr: {err}"
    );
}

#[test]
fn cc1205_tk_mk_codec_060_origin_parent_fingerprint_mismatch_refusal_names_the_remedy() {
    let (code, err) =
        bundle_descriptor(&format!("wpkh([deadbeef/84h/0h/0h]{DEPTH1_XPUB}/<0;1>/*)"));
    assert_eq!(code, Some(2), "stderr: {err}");
    assert!(
        err.contains("error: mk1 invalid card: origin fingerprint deadbeef is not the depth-1 key's parent fingerprint 3442193e; at depth 1 the parent is the master. Leave the origin fingerprint out with --privacy-preserving, or give the key's parent's: 3442193e\n"),
        "stderr: {err}"
    );
}

#[test]
fn cc1205_tk_mk_codec_060_master_parent_fingerprint_nonzero_refusal_has_no_remedy_line() {
    use bitcoin::base58;
    let mut raw = base58::decode_check(MASTER_XPUB).unwrap();
    raw[5..9].copy_from_slice(&[1, 1, 1, 1]);
    let bad = base58::encode_check(&raw);
    let (code, err) = bundle_descriptor(&format!("wpkh([41d63b50/84h/0h/0h]{bad}/<0;1>/*)"));
    assert_eq!(code, Some(2), "stderr: {err}");
    assert!(
        err.contains("error: mk1 invalid card: depth-0 key has parent fingerprint 01010101; BIP 32 requires 00000000 for a master key\n"),
        "stderr: {err}"
    );
    assert!(
        !err.contains("Leave the origin fingerprint out"),
        "stderr: {err}"
    );
}

// ---------------- fold of re-review tk286 I1+I2 (Brian 12-06): the remedy at the minting call sites only ----------------
fn import_wallet_descriptor(desc: &str) -> (Option<i32>, String) {
    let o = mnemonic()
        .args([
            "import-wallet",
            "--format",
            "descriptor",
            "--blob",
            "-",
            "--json",
        ])
        .write_stdin(desc.to_string())
        .output()
        .unwrap();
    (o.status.code(), String::from_utf8(o.stderr).unwrap())
}

#[test]
fn cc1205_tk_mk_codec_060_import_wallet_refusal_gives_no_leave_out_branch() {
    let (code, err) =
        import_wallet_descriptor(&format!("wpkh([deadbeef/84h/0h/0h]{MASTER_XPUB}/<0;1>/*)"));
    assert_eq!(code, Some(2), "stderr: {err}");
    assert!(
        err.contains("error: mk1 invalid card: origin fingerprint deadbeef is not the depth-0 key's own fingerprint 41d63b50. Give the key's own: 41d63b50\n"),
        "stderr: {err}"
    );
    let (code, err) =
        import_wallet_descriptor(&format!("wpkh([deadbeef/84h/0h/0h]{DEPTH1_XPUB}/<0;1>/*)"));
    assert_eq!(code, Some(2), "stderr: {err}");
    assert!(
        err.contains("error: mk1 invalid card: origin fingerprint deadbeef is not the depth-1 key's parent fingerprint 3442193e; at depth 1 the parent is the master. Give the key's parent's: 3442193e\n"),
        "stderr: {err}"
    );
    assert!(
        !err.contains("Leave the origin fingerprint out"),
        "stderr: {err}"
    );
}

#[test]
fn cc1205_tk_mk_codec_060_verify_bundle_reader_refusal_has_no_remedy() {
    let legacy = [
        "mk1qpwlvhpqqsqh0kt4qh02m0h0lcqqfz9jrcqqqqqqq8fg50jnelayr8kpytyk3ve9ncttv5rkf92ffktu4cgthlkrcdhsx674v646l83teh6e",
        "mk1qpwlvhppdqa0rwjhgw7lc7vvlq2wlm4tyu67c5ketm8d228xj2uwxnzw2e55w02fpgyjckqmt8lax7h",
    ];
    let md1 = [
        "md1fz97tpqpqpm6jzzqqvqpdqm6kmamc4gyqr5528eful7jpnmqj9scccsl239j9p37",
        "md1fz97tpqvk3ve9ncttv5rkf92ffktu4cgthlkrcdhsx6p67xa9wseqs7l83g4emnu",
        "md1fz97tpq3mmlre3nupfmlw4vnntmzjm90va4fgu6ft3c6vfetxjqmj33krtt49e4x",
    ];
    let mut a = vec![
        "verify-bundle".to_string(),
        "--network".into(),
        "mainnet".into(),
        "--descriptor".into(),
        format!("wpkh([deadbeef/84h/0h/0h]{MASTER_XPUB}/<0;1>/*)"),
    ];
    for m in legacy {
        a.push("--mk1".into());
        a.push(m.into());
    }
    for m in md1 {
        a.push("--md1".into());
        a.push(m.into());
    }
    let o = mnemonic().args(&a).output().unwrap();
    let err = String::from_utf8(o.stderr).unwrap();
    assert_eq!(o.status.code(), Some(2), "stderr: {err}");
    assert!(err.contains("error: mk1 invalid card: "), "stderr: {err}");
    assert!(
        !err.contains("Leave the origin fingerprint out"),
        "stderr: {err}"
    );
}

#[test]
fn cc1205_tk_mk_codec_060_printed_remedy_runs() {
    for (xpub, fp) in [(MASTER_XPUB, "41d63b50"), (DEPTH1_XPUB, "3442193e")] {
        let o = mnemonic()
            .args([
                "bundle",
                "--network",
                "mainnet",
                "--privacy-preserving",
                "--descriptor",
                &format!("wpkh([deadbeef/84h/0h/0h]{xpub}/<0;1>/*)"),
            ])
            .output()
            .unwrap();
        assert_eq!(
            o.status.code(),
            Some(0),
            "privacy-preserving: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        let (code, err) = bundle_descriptor(&format!("wpkh([{fp}/84h/0h/0h]{xpub}/<0;1>/*)"));
        assert_eq!(code, Some(0), "named fingerprint: {err}");
    }
}

// ---------------- fold of review tk-b-s1 I1: the manual's "a failing call prints nothing" exception ----------------
/// Characterizes the code the I1 manual texts describe (passes on the stage B head; not a RED row).
#[test]
fn cc1205_tk_repair_mk1_invalid_card_prints_every_group_at_exit_2() {
    const MD1: [&str; 3] = [
        "md1fz97tpqpqpm6jzzqqvqpdqm6kmamc4gyqr5528eful7jpnmqj9scccsl239j9p37",
        "md1fz97tpqvk3ve9ncttv5rkf92ffktu4cgthlkrcdhsx6p67xa9wseqs7l83g4emnu",
        "md1fz97tpq3mmlre3nupfmlw4vnntmzjm90va4fgu6ft3c6vfetxjqmj33krtt49e4x",
    ];
    let mut args = vec!["repair", "--mk1", LEGACY_I8[0], "--mk1", LEGACY_I8[1]];
    for m in MD1 {
        args.extend(["--md1", m]);
    }
    let o = mnemonic().args(&args).output().unwrap();
    let out = String::from_utf8(o.stdout).unwrap();
    assert_eq!(
        o.status.code(),
        Some(2),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    for s in LEGACY_I8.iter().chain(MD1.iter()) {
        assert!(out.lines().any(|l| l == *s), "{out}");
    }
}
