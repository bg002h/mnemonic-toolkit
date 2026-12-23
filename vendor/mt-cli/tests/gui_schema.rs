//! GUI tabs spec §6 (mnemonic-gui `design/SPEC_gui_mr_mt_me_tabs.md`):
//! `mt gui-schema` is a HIDDEN verb that prints one line of JSON describing the
//! clap tree: md's builder plus the toolkit v5 per-flag fields (`secret`,
//! `default_value`, `global`), `"version": 5`, empty `conditional_rules`, a
//! `CLI_ONLY_FLAGS` table, a per-positional `secret`, and `stdin_secret: true`
//! on the four verbs that read a secret from stdin by default. Hidden args
//! (`mt`'s `-` positional) are skipped.

use serde_json::Value;
use std::process::Command;

fn schema() -> Value {
    let o = Command::new(env!("CARGO_BIN_EXE_mt"))
        .arg("gui-schema")
        .env("PATH", "/nonexistent")
        .output()
        .unwrap();
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let text = String::from_utf8(o.stdout).unwrap();
    assert_eq!(text.lines().count(), 1, "one line of JSON: {text}");
    assert!(o.stderr.is_empty(), "stderr: {:?}", o.stderr);
    serde_json::from_str(&text).unwrap()
}

fn sub<'a>(v: &'a Value, name: &str) -> &'a Value {
    v["subcommands"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == name)
        .unwrap_or_else(|| panic!("no subcommand {name} in {v}"))
}

fn flag<'a>(s: &'a Value, name: &str) -> Option<&'a Value> {
    s["flags"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["name"] == name)
}

fn names(v: &Value) -> Vec<String> {
    v["subcommands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn gui_schema_envelope_is_version_5_for_mt() {
    let v = schema();
    assert_eq!(v["version"], 5);
    assert_eq!(v["cli"], "mt");
}

#[test]
fn gui_schema_lists_every_visible_verb_and_not_itself() {
    let v = schema();
    let mut got = names(&v);
    got.sort();
    assert_eq!(got, ["decode", "encode", "inspect", "verify"]);
    assert!(
        !got.iter()
            .any(|n| n == "gui-schema" || n == "help" || n == "repair")
    );
}

#[test]
fn gui_schema_is_hidden_from_help() {
    let o = Command::new(env!("CARGO_BIN_EXE_mt"))
        .arg("--help")
        .output()
        .unwrap();
    let help = String::from_utf8(o.stdout).unwrap();
    assert!(!help.contains("gui-schema"), "{help}");
}

#[test]
fn gui_schema_conditional_rules_are_empty() {
    let v = schema();
    for s in v["subcommands"].as_array().unwrap() {
        let r = &s["conditional_rules"];
        assert!(
            r.is_null() || r.as_array().is_some_and(Vec::is_empty),
            "{s}"
        );
    }
}

#[test]
fn gui_schema_stdin_secret_is_on_the_four_verbs_and_dash_is_not_emitted() {
    let v = schema();
    let mut got: Vec<&str> = v["subcommands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap())
        .collect();
    got.sort();
    assert_eq!(got, ["decode", "encode", "inspect", "verify"]);
    for s in v["subcommands"].as_array().unwrap() {
        let name = s["name"].as_str().unwrap();
        assert_eq!(s["stdin_secret"], true, "{name}: stdin_secret");
        assert_eq!(
            s["positionals"],
            serde_json::json!([]),
            "{name}: the hidden `-` is not emitted"
        );
    }
}

/// No flag in `mt` carries a secret VALUE: the transaction and the mt1 strings
/// travel on stdin or `--in FILE` (a path, never a secret), and argv material is
/// taken before clap (§8.2f), so clap has no secret positional either. Pinned as
/// a table so adding one is a deliberate edit, and a heuristic keeps a future
/// secret-looking value flag from being left unmarked.
#[test]
fn gui_schema_no_flag_is_secret_and_secret_looking_value_flags_are_marked() {
    let v = schema();
    for s in v["subcommands"].as_array().unwrap() {
        for f in s["flags"].as_array().unwrap() {
            let fname = f["name"].as_str().unwrap();
            let marked = f["secret"] == true;
            let looks = [
                "seed", "secret", "pass", "phrase", "mnemonic", "key", "preimage", "psbt", "tx",
                "hex", "mt1",
            ]
            .iter()
            .any(|w| fname.contains(w));
            let value_flag = f["kind"] != "boolean" && f["kind"] != "number";
            // `--transaction` and `--bitcoin-cli` take a PATH (kind "path"): a
            // path is never a secret.
            if looks && value_flag && f["kind"] != "path" {
                assert!(
                    marked,
                    "{} {fname} looks secret but is not marked",
                    s["name"]
                );
            }
            assert!(
                !marked,
                "{} {fname} is marked secret; update this pin",
                s["name"]
            );
        }
        for p in s["positionals"].as_array().unwrap() {
            assert!(p.get("secret").is_none(), "{} {p}", s["name"]);
        }
    }
}

#[test]
fn gui_schema_flags_carry_kind_default_and_required() {
    let v = schema();
    let enc = sub(&v, "encode");
    let sep = flag(enc, "--separator").unwrap();
    assert_eq!(sep["kind"], "text");
    assert_eq!(sep["default_value"], " ");
    assert_eq!(sep["required"], false);
    let gs = flag(enc, "--group-size").unwrap();
    assert_eq!(gs["kind"], "number");
    assert!(gs.get("default_value").is_none(), "{gs}");
    let bc = flag(enc, "--bitcoin-cli").unwrap();
    assert_eq!(bc["kind"], "path");
    assert_eq!(bc["default_value"], "bitcoin-cli");
    assert_eq!(flag(enc, "--qr").unwrap()["kind"], "boolean");
    assert_eq!(
        flag(sub(&v, "verify"), "--transaction").unwrap()["kind"],
        "path"
    );
    for verb in ["encode", "decode", "verify", "inspect"] {
        let s = sub(&v, verb);
        assert_eq!(flag(s, "--in").unwrap()["kind"], "path", "{verb}");
        assert!(flag(s, "--help").is_none() && flag(s, "--version").is_none());
        assert!(flag(s, "-").is_none(), "{verb}: hidden `-`");
        for f in s["flags"].as_array().unwrap() {
            assert!(
                f.get("global").is_none(),
                "{verb} {f}: mt has no global flag"
            );
        }
    }
}

/// `mt` has no flag a GUI cannot drive (no terminal prompt, no passphrase
/// reader), so its `CLI_ONLY_FLAGS` table is empty and every clap flag of every
/// visible verb is emitted: the schema's flag names equal each verb's
/// `--help` flag names.
#[test]
fn gui_schema_cli_only_flags_is_empty_so_every_help_flag_is_emitted() {
    let v = schema();
    for verb in ["encode", "decode", "verify", "inspect"] {
        let o = Command::new(env!("CARGO_BIN_EXE_mt"))
            .args([verb, "--help"])
            .env("PATH", "/nonexistent")
            .output()
            .unwrap();
        let help = String::from_utf8(o.stdout).unwrap();
        let mut from_help: Vec<String> = help
            .lines()
            .filter_map(|l| {
                l.trim_start()
                    .strip_prefix("--")
                    .or(l.trim_start().split(", --").nth(1))
            })
            .map(|r| format!("--{}", r.split([' ', '=']).next().unwrap()))
            .filter(|f| f != "--help" && f != "--version")
            .collect();
        from_help.sort();
        from_help.dedup();
        let mut emitted: Vec<String> = sub(&v, verb)["flags"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["name"].as_str().unwrap().to_string())
            .collect();
        emitted.sort();
        assert_eq!(emitted, from_help, "{verb}");
    }
}
