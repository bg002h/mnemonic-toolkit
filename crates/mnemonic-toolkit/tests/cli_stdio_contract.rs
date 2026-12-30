//! FIX_stdio_contract (design/FIX_stdio_contract.md): one test per row, named for its row.
//!
//! Each test runs the row's command, taken verbatim from `design/FIX_stdio_contract.rows.tsv`
//! (so the printed command is the one that runs), through `bash -c` in a fresh tempdir with
//! the runner's fixtures, and asserts the GREEN column. Test data: public vectors only
//! (BIP-39 all-zero phrase, the SLIP-39 vector 1 share, the Electrum field-encryption vector,
//! the mt1 v1 vector 0, tpubs of the abandon wallet on signet).
//!
//! Platform: Unix only (bash). Every row but R39b is Linux only (`/dev/stdout`, os error texts,
//! symlinks and hard links, file modes); R39b is `cfg(unix)` so the macOS lane runs the
//! descriptor case. P61 and R39e hold only for a non-root user.
#![cfg(unix)]

use std::process::{Command, Stdio};

const ROWS: &str = include_str!("../../../design/FIX_stdio_contract.rows.tsv");
const V0: &str = include_str!("../../../design/FIX_stdio_contract.v0.txt");

const PH: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const P11: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon";
const MS1: &str = "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f";
const S1: &str = "duckling enlarge academic academic agency result length solution fridge kidney coal piece deal husband erode duke ajar critical decision keyboard";
const CT: &str = "ABEiM0RVZneImaq7zN3u/zY0181f7qAY/NWiVQFLdHE=";

/// D5.2's refusal text.
const D5_TEXT: &str = "error: electrum-decrypt: the --json-out file and the --decrypt-password-file file are the same file (the same path, a symlink or a hard link), and mnemonic does not write into a file it reads its input from. Write to a new name.\n";

struct Out {
    exit: i32,
    stdout: String,
    stderr: String,
}

fn row_cmd(id: &str) -> &'static str {
    ROWS.lines()
        .filter(|l| !l.starts_with('#'))
        .find_map(|l| l.split_once('\t').filter(|(i, _)| *i == id).map(|(_, c)| c))
        .unwrap_or_else(|| panic!("no row {id} in the rows file"))
}

fn bash_in(dir: &std::path::Path, script: &str, x: &[(&str, String)]) -> std::process::Output {
    let bin = assert_cmd::cargo::cargo_bin("mnemonic");
    let bindir = bin.parent().unwrap().to_path_buf();
    let path = format!(
        "{}:{}",
        bindir.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let mut c = Command::new("bash");
    c.arg("-c")
        .arg(script)
        .current_dir(dir)
        .env("PATH", path)
        .env("PH", PH)
        .env("P11", P11)
        .env("MS1", MS1)
        .env("S1", S1)
        .env("CT", CT)
        .env("LC_ALL", "C.UTF-8")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .stdin(Stdio::null());
    for (k, v) in x {
        c.env(k, v);
    }
    c.output().unwrap()
}

/// The runner's `setup()`, then the row's command (umask 022 as the runner).
fn run_row(id: &str) -> Out {
    run_script(row_cmd(id))
}

/// The runner's `setup()`, then `script` (umask 022 as the runner).
fn run_script(script: &str) -> Out {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let w = |name: &str, body: &[u8]| std::fs::write(d.join(name), body).unwrap();
    w("old.txt", b"old\n");
    w("pw.txt", b"test-password\n");
    w("phrase.txt", format!("{PH}\n").as_bytes());
    w("p11.txt", format!("{P11}\n").as_bytes());
    w("ms1.txt", format!("{MS1}\n").as_bytes());
    w("s.txt", format!("{S1}\n").as_bytes());
    w("bom.txt", format!("\u{feff}{MS1}\n").as_bytes());
    w("bom2.txt", format!("\u{feff}\u{feff}{MS1}\n").as_bytes());
    w("bomline2.txt", format!("{MS1}\n\u{feff}{MS1}\n").as_bytes());
    w("bad.txt", b"x\xffy\n");
    std::fs::create_dir(d.join("dd")).unwrap();
    w("v0.txt", V0.as_bytes());
    w("bomv0.txt", format!("\u{feff}{V0}").as_bytes());
    let pre = bash_in(
        d,
        "mnemonic seed-xor split --from phrase=- --shares 2 --deterministic-from-master < phrase.txt > xor.txt 2>/dev/null; \
         mnemonic seedqr encode --from phrase=- < phrase.txt > qr.txt 2>/dev/null",
        &[],
    );
    assert!(pre.status.success() || d.join("xor.txt").exists());
    let xor = std::fs::read_to_string(d.join("xor.txt")).unwrap();
    let mut it = xor.lines();
    let x = [
        ("X1", it.next().unwrap().to_string()),
        ("X2", it.next().unwrap().to_string()),
    ];
    let o = bash_in(d, &format!("umask 022; {script}"), &x);
    Out {
        exit: o.status.code().unwrap(),
        stdout: String::from_utf8(o.stdout).unwrap(),
        stderr: String::from_utf8(o.stderr).unwrap(),
    }
}

#[test]
#[cfg(unix)]
fn stdio_r39b() {
    let o = run_row("R39b");
    assert_eq!(o.stdout, "rc=8\ntest-password\n");
    assert_eq!(o.stderr, D5_TEXT);
    assert_eq!(o.exit, 0);
}

#[cfg(target_os = "linux")]
mod linux_rows {
    use super::*;

    const NOT_REC: &str = "error: line 1 of stdin (51 characters) does not begin with a recognized HRP prefix (expected one of: ms1, mk1, md1, mt1); the value is not shown\n";
    const BEARER: &str = "warning: stdout carries private key material (can spend) — encrypt it (e.g. '| age -e ...')\n";
    const VERIFY: &str =
        "note: verify the recovered wallet's expected derived address before trusting\n";
    const ENTROPY_WARN: &str = "warning: this hex is the entropy of a phrase only if the shares were made from a phrase or its entropy, as `mnemonic slip39 split` makes them. Shares made by a Trezor or another SLIP-39 wallet hold the seed itself: a phrase made from this hex then opens ANOTHER wallet, an empty one. Restore those shares in a SLIP-39 wallet.\n";
    const D7_WARN: &str = "warning: slip39 combine: the passphrase has a character outside printable ASCII, which SLIP-39 does not allow (only characters 32 to 126); it was used as given, byte for byte, so a wallet that follows SLIP-39 may refuse it.\n";
    /// The line of every passphrase with a control character (a tab, DEL).
    fn control_warn(from: &str) -> String {
        format!("warning: --passphrase from {from} contains a line break or another control character (after removing one trailing line end); it is used exactly as it is, and it opens another wallet than without it. Most wallets cannot type it: check for an extra blank line or a second line\n")
    }
    const CLAP_OUTPUT: &str = "error: unexpected argument '--output' found\n\n  tip: a similar argument exists: '--out'\n\nFor more information, try '--help'.\n";
    const UNVERIFIED: &str = "UNVERIFIED: no --expect-fingerprint/--expect-xpub supplied; verify the master fingerprint above (73c5da0a) against your records before importing\nnote: stdout is watch-only — public keys only, cannot spend\n";
    const D42_OUT: &str = "error: the --out file already exists; refusing to overwrite it (name a new file, or remove the old one first)\n";
    const D42_JSON: &str = "error: the --json-out file already exists; refusing to overwrite it (name a new file, or remove the old one first)\n";

    /// An R row equals its O row byte for byte (exit, stdout, stderr), and the O row is the
    /// clean run (exit 0).
    fn equals_oracle(r: &str, o: &str) {
        let a = run_row(r);
        let b = run_row(o);
        assert_eq!(b.exit, 0, "oracle {o} must succeed: {}", b.stderr);
        assert_eq!(a.exit, b.exit, "{r} exit vs {o}; stderr: {}", a.stderr);
        assert_eq!(a.stdout, b.stdout, "{r} stdout vs {o}");
        assert_eq!(a.stderr, b.stderr, "{r} stderr vs {o}");
    }

    fn check(id: &str, exit: i32, stdout: &str, stderr: &str) {
        let o = run_row(id);
        assert_eq!(o.stdout, stdout, "{id} stdout");
        assert_eq!(o.stderr, stderr, "{id} stderr");
        assert_eq!(o.exit, exit, "{id} exit");
    }

    /// The same but the stderr is not pinned (the GREEN column names none).
    fn check_out(id: &str, exit: i32, stdout: &str) {
        let o = run_row(id);
        assert_eq!(o.stdout, stdout, "{id} stdout; stderr: {}", o.stderr);
        assert_eq!(o.exit, exit, "{id} exit");
    }

    #[test]
    fn stdio_p0() {
        let o = run_row("P0");
        assert_eq!(o.exit, 0);
        assert_eq!(
            o.stdout,
            "kind: ms1\ntag: entr\npayload_kind: Entr\nbyte_length: 16\nbit_strength: 128\nentropy_hex: <suppressed; pass --reveal-secret to print>\n"
        );
        assert_eq!(o.stderr, BEARER);
    }

    #[test]
    fn stdio_r1() {
        equals_oracle("R1", "O1");
    }
    #[test]
    fn stdio_r2() {
        equals_oracle("R2", "O2");
    }
    #[test]
    fn stdio_r3() {
        equals_oracle("R3", "O3");
    }
    #[test]
    fn stdio_r4() {
        equals_oracle("R4", "O4");
    }
    #[test]
    fn stdio_r5() {
        equals_oracle("R5", "O5");
    }
    #[test]
    fn stdio_r6() {
        equals_oracle("R6", "O6");
        let o = run_row("R6");
        assert!(o.stdout.starts_with("rc=0\nmt1p64chqq9qq"), "{}", o.stdout);
        assert!(!o.stderr.contains("UNREADABLE STRING"), "{}", o.stderr);
    }
    /// D1.1's fourth read, `run_mt1`'s own `--in` file read (typed mt1 string plus `--in F`):
    /// no R row reaches it, so this extra test (not a row) pins it against its no-BOM twin.
    #[test]
    fn stdio_d1_1_run_mt1_in_file() {
        let bom = run_script(
            "{ printf '\\357\\273\\277'; sed 1d v0.txt; } > b26.txt; umask 077; mnemonic repair \"$(sed -n 1p v0.txt)\" --in b26.txt > o.txt 2> e.txt; echo \"rc=$?\"; cat o.txt; grep -v '^ ' e.txt",
        );
        let clean = run_script(
            "sed 1d v0.txt > b26.txt; umask 077; mnemonic repair \"$(sed -n 1p v0.txt)\" --in b26.txt > o.txt 2> e.txt; echo \"rc=$?\"; cat o.txt; grep -v '^ ' e.txt",
        );
        assert!(
            clean.stdout.starts_with("rc=0\nmt1p64chqq9qq"),
            "{}",
            clean.stdout
        );
        assert!(
            !clean.stdout.contains("UNREADABLE STRING"),
            "{}",
            clean.stdout
        );
        assert_eq!(bom.stdout, clean.stdout);
        assert_eq!(bom.exit, clean.exit);
    }

    #[test]
    fn stdio_r7() {
        equals_oracle("R7", "O7");
        let o = run_row("R7");
        assert!(!o.stdout.contains("UNREADABLE STRING"), "{}", o.stdout);
    }

    #[test]
    fn stdio_r8() {
        check("R8", 2, "", NOT_REC);
    }

    #[test]
    fn stdio_p9() {
        check(
            "P9",
            2,
            "",
            "error: line 2 of stdin (51 characters) does not begin with a recognized HRP prefix (expected one of: ms1, mk1, md1, mt1); the value is not shown\n",
        );
    }

    #[test]
    fn stdio_p10() {
        let o = run_row("P10");
        assert_eq!(o.exit, 0);
        assert_eq!(o.stdout, "rc=0\n6\n");
        // mt 0.7.0 reads a UTF-8 byte order mark.
        assert!(!o.stderr.contains("UNREADABLE STRING"), "{}", o.stderr);
        assert!(o.stderr.contains("6 chunks, set 0xd5717"), "{}", o.stderr);
    }

    #[test]
    fn stdio_r11() {
        check(
            "R11",
            32,
            "",
            "error: repair: cannot read the --in file: No such file or directory (os error 2)\n",
        );
    }
    #[test]
    fn stdio_r12() {
        check(
            "R12",
            32,
            "",
            "error: repair: cannot read the --in file: Is a directory (os error 21)\n",
        );
    }
    #[test]
    fn stdio_r13() {
        check(
            "R13",
            2,
            "",
            "error: repair: the --in file is not UTF-8 text\n",
        );
    }
    #[test]
    fn stdio_r14() {
        check(
            "R14",
            32,
            "",
            "error: repair: cannot read the --in file: No such file or directory (os error 2)\n",
        );
    }
    #[test]
    fn stdio_r15() {
        check(
            "R15",
            32,
            "",
            "error: nostr: cannot read the --secret-file file: No such file or directory (os error 2)\n",
        );
    }
    #[test]
    fn stdio_r16() {
        check(
            "R16",
            2,
            "",
            "error: nostr: the --secret-file file is not UTF-8 text\n",
        );
    }
    #[test]
    fn stdio_r17() {
        check(
            "R17",
            32,
            "",
            "error: nostr: cannot read the --secret-file file: Is a directory (os error 21)\n",
        );
    }
    #[test]
    fn stdio_r18() {
        check(
            "R18",
            32,
            "",
            "error: silent-payment: cannot read the --secret-file file: No such file or directory (os error 2)\n",
        );
    }
    #[test]
    fn stdio_r19() {
        check(
            "R19",
            2,
            "",
            "error: silent-payment: the --secret-file file is not UTF-8 text\n",
        );
    }

    #[test]
    fn stdio_p20() {
        check(
            "P20",
            0,
            "nostr key (secret)\n  x-only:      7e7e9c42a91bfef19fa929e5fda1b72e0ebc1a4c1141673e2794234d86addf4e\n  script-type: p2tr\n  descriptor:  tr(7e7e9c42a91bfef19fa929e5fda1b72e0ebc1a4c1141673e2794234d86addf4e)#548pk2gr\n  address:     tb1pvvymzaajnverlq90cqupmtwep2txzarvvwqfs4p8jfvkepqaws5s0mcp46\n  wif:         cR4cNh2syzx3XJsY1hzD3J3X4MMsRjgkmuDRWWdqdmK9Kg1Swr61\n",
            &format!(
                "{BEARER}warning: this run is on signet, a test network, because --network says so; this key names no network. A wallet holding real bitcoin is read with --network mainnet.\n"
            ),
        );
    }

    #[test]
    fn stdio_r21() {
        check("R21", 0, "rc=0\n1\n-rw-------\n", "");
    }
    #[test]
    fn stdio_r22() {
        check("R22", 0, "rc=0\n1\n", "");
    }
    #[test]
    fn stdio_r23() {
        check("R23", 0, "rc=0\n1\n", "");
    }
    #[test]
    fn stdio_r24() {
        check("R24", 0, &format!("{PH}\nrc=0\n1\n"), "");
    }
    #[test]
    fn stdio_r25() {
        check("R25", 0, "bb54aac4b89dc868ba37d9cc21b2cece\nrc=0\n1\n", "");
    }
    #[test]
    fn stdio_r26() {
        check("R26", 0, "rc=0\n1\n", "");
    }
    #[test]
    fn stdio_r27() {
        check("R27", 0, &format!("rc=0\n1\n{MS1}\n"), "");
    }
    #[test]
    fn stdio_r27d() {
        check(
            "R27d",
            0,
            "rc=0\n0\nmnemonic: replaced the --out value (argument 5, 50 characters)\n",
            "",
        );
    }
    #[test]
    fn stdio_p28() {
        check("P28", 0, "rc=0\n0\nnew.json\n", "");
    }
    #[test]
    fn stdio_p29() {
        check("P29", 0, "rc=0\n0\n129\n", "");
    }
    #[test]
    fn stdio_p30() {
        check(
            "P30",
            32,
            "",
            "error: --json-out write dd: Is a directory (os error 21)\n",
        );
    }
    #[test]
    fn stdio_r31() {
        // A link is refused since 2026-12-25; the link stays.
        check("R31", 0, "rc=32\nlink\n", "");
    }
    #[test]
    fn stdio_r32() {
        check("R32", 0, "rc=0\nmnemonic: replaced 'o ld.txt'\n", "");
    }
    #[test]
    fn stdio_r33() {
        check("R33", 0, "rc=0\nmnemonic: replaced ./-o.txt\n", "");
    }
    #[test]
    fn stdio_r33b() {
        check("R33b", 0, "rc=0\n3\nmnemonic: replaced './-o ld.txt'\n", "");
    }
    #[test]
    fn stdio_r34() {
        check(
            "R34",
            0,
            "rc=0\nmnemonic: replaced the --json-out file\n",
            "",
        );
    }
    #[test]
    fn stdio_r35() {
        check("R35", 0, "rc=0\nmnemonic: replaced 'it'\\''s.txt'\n", "");
    }
    #[test]
    fn stdio_p36() {
        check("P36", 0, "bb54aac4b89dc868ba37d9cc21b2cece\nrc=0\n1\n", "");
    }

    #[test]
    fn stdio_r37() {
        check("R37", 0, "rc=8\ntest-password\n", D5_TEXT);
    }
    #[test]
    fn stdio_r38() {
        check("R38", 0, "rc=8\ntest-password\n", D5_TEXT);
    }
    #[test]
    fn stdio_r39() {
        check("R39", 0, "rc=8\ntest-password\n", D5_TEXT);
    }
    #[test]
    fn stdio_r39c() {
        check("R39c", 0, "rc=8\ntest-password\n", D5_TEXT);
    }
    #[test]
    fn stdio_r39d() {
        check("R39d", 0, "rc=8\ntest-password\n", D5_TEXT);
    }
    #[test]
    fn stdio_r39e() {
        check("R39e", 0, "rc=8\ntest-password\n", D5_TEXT);
    }
    #[test]
    fn stdio_r40() {
        check("R40", 0, "rc=0\n1\n", "");
    }
    #[test]
    fn stdio_p41() {
        check(
            "P41",
            8,
            "",
            "error: repair: --out ms1.txt is the --in file, which the input is read from; the repaired strings may not overwrite it. Nothing was read and nothing was written.\n",
        );
    }

    #[test]
    fn stdio_r42() {
        check(
            "R42",
            0,
            "rc=0\n0\nmaster fingerprint: 73c5da0a  (passphrase: none)\n",
            UNVERIFIED,
        );
    }
    #[test]
    fn stdio_r43() {
        check("R43", 64, "", CLAP_OUTPUT);
    }
    #[test]
    fn stdio_r44() {
        check_out("R44", 0, "rc=0\n-rw-------\n");
    }
    #[test]
    fn stdio_r45() {
        check("R45", 64, "", CLAP_OUTPUT);
    }
    #[test]
    fn stdio_r46() {
        check("R46", 0, "rc=32\nold\n", D42_OUT);
    }
    #[test]
    fn stdio_r47() {
        check_out("R47", 0, "rc=0\nsame\n");
    }
    #[test]
    fn stdio_r48() {
        check("R48", 0, "      --out <FILE>\n", "");
    }
    #[test]
    fn stdio_r49() {
        check("R49", 0, "      --out <FILE>\n", "");
    }

    #[test]
    fn stdio_r50() {
        check(
            "R50",
            0,
            "48773706920cdb53302ecedecbafa676\n",
            &format!("{D7_WARN}{BEARER}{VERIFY}{ENTROPY_WARN}"),
        );
    }
    #[test]
    fn stdio_p51() {
        check(
            "P51",
            0,
            "bb54aac4b89dc868ba37d9cc21b2cece\n",
            &format!("{BEARER}{VERIFY}{ENTROPY_WARN}"),
        );
    }
    #[test]
    fn stdio_r52() {
        check(
            "R52",
            0,
            "02cfcbdf9db13ea611610e2e73fe8472\n",
            &format!(
                "{}{D7_WARN}{BEARER}{VERIFY}{ENTROPY_WARN}",
                control_warn("stdin")
            ),
        );
    }
    #[test]
    fn stdio_p53() {
        check(
            "P53",
            0,
            "bb54aac4b89dc868ba37d9cc21b2cece\n",
            &format!("{BEARER}{VERIFY}{ENTROPY_WARN}"),
        );
    }
    #[test]
    fn stdio_p54() {
        check(
            "P54",
            0,
            "862b33cef1d4b88eb43a817052370725\n",
            &format!("{BEARER}{VERIFY}{ENTROPY_WARN}"),
        );
    }
    #[test]
    fn stdio_r55() {
        check(
            "R55",
            0,
            "299702ee1b7552ceb2d94f4acfbaa2fd\n",
            &format!(
                "{}{D7_WARN}{BEARER}{VERIFY}{ENTROPY_WARN}",
                control_warn("environment variable P5")
            ),
        );
    }
    #[test]
    fn stdio_p56() {
        check(
            "P56",
            0,
            "3972a9318cf16a33ee9b0564c5a0bd0b\n",
            &format!("{BEARER}{VERIFY}{ENTROPY_WARN}"),
        );
    }
    #[test]
    fn stdio_r57() {
        check(
            "R57",
            2,
            "",
            "error: slip39 combine: share at position 1: word at position 20 not in SLIP-39 wordlist\n",
        );
    }
    #[test]
    fn stdio_r57b() {
        let o = run_row("R57b");
        assert_eq!(o.stdout, "rc=2\n", "R57b stdout");
        assert_eq!(
            o.stderr, "error: slip39 combine: insufficient shares for group 0: need 2, got 1\n",
            "R57b stderr"
        );
        assert!(
            !o.stderr.contains(D7_WARN.trim_end()),
            "R57b: a failing combine printed the D7 warning"
        );
        assert_eq!(o.exit, 0, "R57b exit");
    }
    #[test]
    fn stdio_p58() {
        check(
            "P58",
            // `split` makes shares, so it holds the limit (ruled 2026-11-23).
            // The 1 is `grep -c`, which found no share.
            1,
            "rc=8\n0\n",
            "error: the passphrase from environment variable P2 holds a character that is not ASCII at character 3, so it was not used. A command that makes something takes a passphrase of 1 to 100 printable ASCII characters: letters, digits, punctuation and spaces. The commands that read what was made with another one still take it: `restore`, `verify-bundle`, `slip39 combine` and `xpub-search`. None of them gives a private key, a BIP-85 child or a silent-payment address: if you made one of those with this passphrase, the release 0.113.1 of mnemonic makes it again.\n",
        );
    }

    #[test]
    fn stdio_r59() {
        check("R59", 0, "rc=32\nold\n", D42_JSON);
    }
    #[test]
    fn stdio_r60() {
        check_out("R60", 0, "rc=32\n0\nold\n");
    }
    #[test]
    fn stdio_p61() {
        // Holds for a non-root user only (chmod 555 does not stop root).
        check_out("P61", 0, "rc=32\n0\n1\nold\n");
    }
    #[test]
    fn stdio_r62() {
        check("R62", 0, "rc=32\nold\n", D42_OUT);
    }
    #[test]
    fn stdio_r63() {
        check("R63", 0, "rc=32\nold\n", D42_JSON);
    }
    #[test]
    fn stdio_r64() {
        let o = run_row("R64");
        assert_eq!(o.stdout, "rc=64\n");
        assert_eq!(o.stderr,"error: a value is required for '--out <FILE>' but none was supplied\n  [possible values: ]\n\nFor more information, try '--help'.\n");
        assert_eq!(o.exit, 0);
    }
}
