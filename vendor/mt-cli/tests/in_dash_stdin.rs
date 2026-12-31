//! FIX_in_dash_stdin (§6j J1): `--in -` and `--transaction -` read stdin.
//! One test per row of `design/FIX_in_dash_stdin.md` §5 / `.rows.tsv`. Each
//! row runs as printed under `bash -c` in a fresh empty directory with the
//! `mt` binary first on PATH and stdout a pipe (every row ends `| cat`).
//! An `O` row is today's standard-input form; its `R` row must equal it.

mod common;

use common::exit::USAGE;
use std::process::{Command, Stdio};

const S: &str = "mt1p64chqq9qqqqgqqqqqqqyqherdfykhhpey6z2cvafak8804qd7g0dl6v8ex9wr2cvky023sdu3a3jt9kk9kf mt1p64chqq9qqphgdqqqqqqqq0mllllupyqj6vqqqqqqqqzcqpfsw7ph2rt5w54kt768636clsuspvzvuar3fcw mt1p64chqq9qqzj8yqpnzw4vl2rwffqyqqqqqkqq282yyhc2vavd20hvk94pz39hts3u5s9a0qk4x2af8xrd8hm mt1p64chqq9qqrqfrnq3qzyp77h37cnxzvwutegzmzy5zrrrfvrpykdfsckvk03dcq6rcjtvlsj20mpprffz3kd mt1p64chqq9qqylgpzqmhcwhuupdvnrc82rncvzzdahpgjsdwgu52jd7vmxsve9x3w5ujeqyss872ftn0072q8k mt1p64chqq9qq9qdcc7h75twfxyf340c4sgqzhfdq6xtgt7zhxngpwa049l0z59l6jqcqqqqqq0ynq8mcm0lj0x";
const HEX: &str = "020000000001017c8da925af70e49a12b0cea7b639df5037c87b7fa61f262b86ac32c47aa3ba1a0000000000fdffffff02404b4c0000000000160014c1de0dd435d1d4ad97ed1f51d63f91c800cc4eab3ea1b92901000000160014751097c299d6354fbb2c5a84512dd708f2902f5e0247304402207debc7d89984c7717940b622504318d2c184966a618b32cf8b700d0f125b3ffa02206ef875f9c0b5931e0ea1cf0c109bdb8512835c8e51526f99b3419929a2ea7259012103718f5fd45b926226357e2b0400574b41a32d0bf0ae69a02eebea5fbc542ff52060000000";

struct Run {
    code: Option<i32>,
    out: String,
    err: String,
}

/// Run `cmd` under `bash -c` in a fresh empty directory, `mt` first on PATH.
fn row(cmd: &str) -> Run {
    let dir = tempfile::tempdir().unwrap();
    let bin = std::path::Path::new(env!("CARGO_BIN_EXE_mt"))
        .parent()
        .unwrap()
        .to_path_buf();
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let o = Command::new("bash")
        .arg("-c")
        .arg(cmd)
        .current_dir(dir.path())
        .env("PATH", path)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    Run {
        code: o.status.code(),
        out: String::from_utf8_lossy(&o.stdout).into_owned(),
        err: String::from_utf8_lossy(&o.stderr).into_owned(),
    }
}

fn flat(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn strings_to(tail: &str) -> String {
    format!("set -o pipefail; printf '%s\\n' {S} | {tail} | cat")
}

fn hex_to(tail: &str) -> String {
    format!("set -o pipefail; printf '%s\\n' {HEX} | {tail} | cat")
}

/// `r` (the `--in -` form) equals `o` (stdin form) in stdout, stderr and exit,
/// and both exit 0.
fn same_ok(r: &str, o: &str) {
    let (r, o) = (row(r), row(o));
    assert_eq!(o.code, Some(0), "O row: {}", o.err);
    assert_eq!(r.code, o.code, "R stderr: {}", r.err);
    assert_eq!(r.out, o.out);
    assert_eq!(r.err, o.err);
    assert!(!o.out.is_empty() || !o.err.is_empty());
}

#[test]
fn in_dash_r1_decode_reads_stdin() {
    same_ok(
        &strings_to("mt decode --offline --in -"),
        &strings_to("mt decode --offline"),
    );
}

#[test]
fn in_dash_r2_verify_reads_stdin() {
    let r = row(&strings_to("mt verify --in -"));
    assert_eq!(r.code, Some(0), "{}", r.err);
    assert!(
        r.err
            .contains("mt verify: OK — 6 chunks, set 0xd5717, transaction re-derives."),
        "{}",
        r.err
    );
    same_ok(&strings_to("mt verify --in -"), &strings_to("mt verify"));
}

#[test]
fn in_dash_r3_inspect_reads_stdin() {
    same_ok(
        &strings_to("mt inspect --offline --in -"),
        &strings_to("mt inspect --offline"),
    );
}

#[test]
fn in_dash_r4_repair_reads_stdin() {
    same_ok(&strings_to("mt repair --in -"), &strings_to("mt repair"));
}

#[test]
fn in_dash_r5_encode_reads_stdin() {
    same_ok(
        &hex_to("mt encode --offline --in -"),
        &hex_to("mt encode --offline"),
    );
}

#[test]
fn in_dash_r6_transaction_dash_reads_stdin() {
    let setup = format!("set -o pipefail; printf '%s\\n' {S} > s.txt; chmod 600 s.txt; ");
    let r = row(&format!(
        "{setup}printf '%s\\n' {HEX} | mt verify --in s.txt --transaction - | cat"
    ));
    let o = row(&format!(
        "{setup}printf '%s\\n' {HEX} > t.hex; chmod 600 t.hex; mt verify --in s.txt --transaction t.hex | cat"
    ));
    assert_eq!(o.code, Some(0), "{}", o.err);
    assert!(o.err.contains("--transaction matches, on the full txid."));
    assert_eq!(r.code, Some(0), "{}", r.err);
    assert_eq!(r.out, o.out);
    assert_eq!(r.err, o.err);
}

#[test]
fn in_dash_r7_in_dash_and_dash_still_refused() {
    // FIX_stdio_contract (§6j J2): `--in -` is stdin, so `--in - -` is two
    // stdin readers, not "a file and stdin".
    let r = row(&strings_to("mt decode --offline --in - -"));
    assert_eq!(r.code, Some(USAGE), "{}", r.err);
    assert!(
        r.err.starts_with(
            "mt decode: REFUSED — §10.10, --in and the first positional both read stdin, and stdin can be read once"
        ),
        "{}",
        r.err
    );
    assert!(r.err.contains("Give `-` once."), "{}", r.err);
}

#[test]
fn in_dash_r8_empty_stdin_text() {
    let r = row("set -o pipefail; mt decode --offline --in - < /dev/null | cat");
    let o = row("set -o pipefail; mt decode --offline < /dev/null | cat");
    assert_eq!(o.code, Some(2), "{}", o.err);
    assert!(
        o.err
            .starts_with("mt decode: REFUSED — §1.1e, no strings found in the input"),
        "{}",
        o.err
    );
    assert_eq!(r.code, o.code);
    assert_eq!(r.out, o.out);
    assert_eq!(r.err, o.err);
}

#[test]
fn in_dash_r9_dot_slash_dash_is_a_file() {
    let r = row(&format!(
        "set -o pipefail; printf '%s\\n' {S} > ./-; chmod 600 ./-; mt decode --offline --in ./- | head -c 64 | cat"
    ));
    assert_eq!(r.code, Some(0), "{}", r.err);
    assert_eq!(
        r.out,
        "020000000001017c8da925af70e49a12b0cea7b639df5037c87b7fa61f262b86"
    );
}

#[test]
fn in_dash_r10_transaction_dash_after_stdin_strings_refused() {
    // FIX_stdio_contract (§6j J2): the strings and the transaction would both
    // come from stdin, so it is refused before any read (R8's `<J2t>` text).
    let r = row(&strings_to("mt verify --transaction -"));
    assert_eq!(r.code, Some(USAGE), "{}", r.err);
    assert_eq!(r.out, "");
    assert_eq!(
        r.err,
        "mt verify: REFUSED — §10.10, the input (stdin, as none is named) and --transaction both read stdin, and stdin can be read once\n\n  The strings and the transaction would both come from standard input,\n  and mt reads standard input once, to its end: the second reader\n  would find it empty.\n\n  Name one of them as a file: --in FILE for the strings, with no `-`\n  beside it, or --transaction FILE for the transaction.\n"
    );
}

#[test]
fn in_dash_r11_encode_in_dash_beside_argument_remedy() {
    let cmd = format!(
        "H={HEX}; mt encode --in - \"$H\" < /dev/null 2>&1 >/dev/null | tr \"\\n\" \" \" | tr -s \" \" | /usr/bin/grep -c 'or drop `--in -` to read argument 4'"
    );
    let r = row(&cmd);
    assert_eq!(r.out.trim(), "1", "{}", r.err);
    let e = row(&format!(
        "H={HEX}; mt encode --in - \"$H\" < /dev/null >/dev/null 2>e.txt; echo rc=$?; cat e.txt"
    ));
    assert!(e.out.starts_with("rc=64"), "{}", e.out);
    let text = flat(&e.out);
    assert!(
        text.contains("REFUSED — §10.10, `--in -` and argument 4 name two different inputs"),
        "{text}"
    );
    assert!(
        text.contains("`--in -` names standard input and argument 4 ("),
        "{text}"
    );
    assert!(
        text.contains(
            "Drop argument 4 to read standard input, or drop `--in -` to read argument 4."
        ),
        "{text}"
    );
}

#[test]
fn in_dash_r12_transaction_dash_read_failure() {
    let r = row(&format!(
        "set -o pipefail; printf '%s\\n' {S} > s.txt; chmod 600 s.txt; mt verify --in s.txt --transaction - < / | cat"
    ));
    assert_eq!(r.code, Some(32), "{}", r.err);
    assert!(
        r.err
            .starts_with("mt verify: REFUSED — §1.1, cannot read stdin"),
        "{}",
        r.err
    );
    assert!(r.err.contains("Is a directory (os error 21)"), "{}", r.err);
}
