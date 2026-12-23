//! `mt gui-schema` — one line of JSON describing this CLI's flag surface, for
//! the mnemonic-gui `mt` tab (GUI tabs spec §6; `SPEC_mt_v0_1.md` §10 item 10).
//!
//! The shape is md's builder plus the toolkit's v5 per-flag fields:
//!
//! ```json
//! {
//!   "version": 5,
//!   "cli": "mt",
//!   "subcommands": [
//!     { "name", "flags": [ { "name", "required", "kind", "choices": [..] | null,
//!                            "default_value"?, "global"?: true, "secret"?: true } ],
//!       "positionals": [ { "name", "required", "repeating", "secret"?: true } ],
//!       "conditional_rules": [],
//!       "stdin_secret"?: true }
//!   ]
//! }
//! ```
//!
//! * `conditional_rules` is always the empty array: `mt` states no per-frame
//!   visibility rule, and the GUI parses the field.
//! * `stdin_secret: true` marks a verb that reads a secret from stdin by
//!   default: `encode` (a signed transaction), `decode`, `verify` and `inspect`
//!   (`mt1` strings). The GUI sends that input on stdin with no argv token.
//! * Hidden arguments and verbs are skipped (as md's builder does), so the
//!   hidden `-` positional (stdin is already the default) and the hidden
//!   `repair` and `gui-schema` verbs are not emitted.
//! * `gui-schema` is hidden (`#[command(hide = true)]`) and never lists itself.
//!
//! What is secret is decided by the tables below, not guessed from names, and
//! `tests/gui_schema.rs` pins each of them.

use clap::{Arg, ArgAction, Command};
use serde_json::{Map, Value, json};

/// The envelope version. 5 is the toolkit's current emission (per-flag
/// `default_value`, `global` and `secret`).
const SCHEMA_VERSION: u64 = 5;

/// `Cli::command().get_name()` is `mt`; the schema names the program itself.
const CLI_NAME: &str = "mt";

/// Subcommands that never appear in the schema.
const HIDDEN_VERBS: &[&str] = &["gui-schema", "help"];

/// Flags a GUI cannot drive: `(flattened verb, clap arg id)`. Empty on purpose:
/// `mt` never reads a terminal (no passphrase prompt), so every visible flag is
/// one a form can set. `--allow-argv-secret` is a documented no-op that stays
/// emitted; the GUI never sends argv material (spec §4.1).
pub(crate) const CLI_ONLY_FLAGS: &[(&str, &str)] = &[];

/// Value flags that carry a secret: `(flattened verb, clap arg id)`. Empty on
/// purpose: `mt` takes the transaction and the `mt1` strings only on stdin,
/// `--in FILE`, or as argv material that its intake strips before clap runs
/// (§8.2f). `--in` and `--transaction` are paths, never secrets (the GUI never
/// reads the file).
pub(crate) const SECRET_FLAGS: &[(&str, &str)] = &[];

/// Positionals that may carry a secret: `(flattened verb, clap arg id)`. Empty:
/// the only positional clap defines is the hidden `-`, which is not emitted.
pub(crate) const SECRET_POSITIONALS: &[(&str, &str)] = &[];

/// Verbs that read a secret from stdin by default.
pub(crate) const STDIN_SECRET_VERBS: &[&str] = &["encode", "decode", "verify", "inspect"];

/// The schema for `root` (the whole `me` command tree).
pub(crate) fn build_schema(root: &Command) -> Value {
    let globals: Vec<&Arg> = root
        .get_arguments()
        .filter(|a| a.is_global_set() && a.get_id().as_str() != "help")
        .collect();
    let mut subs: Vec<Value> = Vec::new();
    collect(root, "", &globals, &mut subs);
    subs.sort_by(|a, b| {
        a["name"]
            .as_str()
            .unwrap_or_default()
            .cmp(b["name"].as_str().unwrap_or_default())
    });
    json!({
        "version": SCHEMA_VERSION,
        "cli": CLI_NAME,
        "subcommands": subs,
    })
}

/// Walk `parent`'s visible subcommands, flattening a nested verb to
/// `<parent>-<child>`; a parent that has visible children has no entry itself.
fn collect(parent: &Command, prefix: &str, globals: &[&Arg], out: &mut Vec<Value>) {
    for sub in parent.get_subcommands() {
        let name = sub.get_name();
        if HIDDEN_VERBS.contains(&name) || sub.is_hide_set() {
            continue;
        }
        let flat = format!("{prefix}{name}");
        let has_children = sub
            .get_subcommands()
            .any(|c| !HIDDEN_VERBS.contains(&c.get_name()) && !c.is_hide_set());
        if has_children {
            collect(sub, &format!("{flat}-"), globals, out);
        } else {
            out.push(subcommand_to_json(&flat, sub, globals));
        }
    }
}

fn subcommand_to_json(flat: &str, sub: &Command, globals: &[&Arg]) -> Value {
    let global_ids: Vec<&str> = globals.iter().map(|a| a.get_id().as_str()).collect();
    let mut flags: Vec<(String, Value)> = Vec::new();
    let mut positionals: Vec<Value> = Vec::new();
    let mut emit_flag = |arg: &Arg, is_global: bool| {
        if CLI_ONLY_FLAGS.contains(&(flat, arg.get_id().as_str())) {
            return;
        }
        let f = flag_to_json(flat, arg, is_global);
        flags.push((f["name"].as_str().unwrap_or_default().to_owned(), f));
    };
    for arg in sub.get_arguments() {
        if arg.is_hide_set() {
            continue;
        }
        if matches!(
            arg.get_action(),
            ArgAction::Help | ArgAction::HelpShort | ArgAction::HelpLong | ArgAction::Version
        ) {
            continue;
        }
        if arg.is_positional() {
            positionals.push(positional_to_json(flat, arg));
        } else if global_ids.contains(&arg.get_id().as_str()) {
            // A global clap copied into this verb: emitted once, below.
        } else {
            emit_flag(arg, false);
        }
    }
    for ga in globals {
        if !ga.is_hide_set() {
            emit_flag(ga, true);
        }
    }
    flags.sort_by(|a, b| a.0.cmp(&b.0));
    let mut obj = Map::new();
    obj.insert("name".into(), Value::String(flat.to_owned()));
    obj.insert(
        "flags".into(),
        Value::Array(flags.into_iter().map(|(_, v)| v).collect()),
    );
    obj.insert("positionals".into(), Value::Array(positionals));
    obj.insert("conditional_rules".into(), Value::Array(Vec::new()));
    if STDIN_SECRET_VERBS.contains(&flat) {
        obj.insert("stdin_secret".into(), Value::Bool(true));
    }
    Value::Object(obj)
}

fn flag_to_json(flat: &str, arg: &Arg, is_global: bool) -> Value {
    let name = match (arg.get_long(), arg.get_short()) {
        (Some(long), _) => format!("--{long}"),
        (None, Some(short)) => format!("-{short}"),
        (None, None) => arg.get_id().as_str().to_owned(),
    };
    let (kind, choices) = classify_kind(arg);
    let mut obj = Map::new();
    obj.insert("name".into(), Value::String(name));
    obj.insert("required".into(), Value::Bool(arg.is_required_set()));
    obj.insert("kind".into(), Value::String(kind.into()));
    obj.insert("choices".into(), choices);
    if let Some(d) = default_value(arg, kind) {
        obj.insert("default_value".into(), d);
    }
    if is_global {
        obj.insert("global".into(), Value::Bool(true));
    }
    if SECRET_FLAGS.contains(&(flat, arg.get_id().as_str())) {
        obj.insert("secret".into(), Value::Bool(true));
    }
    Value::Object(obj)
}

fn positional_to_json(flat: &str, arg: &Arg) -> Value {
    let repeating = matches!(arg.get_action(), ArgAction::Append | ArgAction::Count)
        || arg.get_num_args().is_some_and(|n| n.max_values() > 1);
    let mut obj = Map::new();
    obj.insert(
        "name".into(),
        Value::String(arg.get_id().as_str().to_owned()),
    );
    obj.insert("required".into(), Value::Bool(arg.is_required_set()));
    obj.insert("repeating".into(), Value::Bool(repeating));
    if SECRET_POSITIONALS.contains(&(flat, arg.get_id().as_str())) {
        obj.insert("secret".into(), Value::Bool(true));
    }
    Value::Object(obj)
}

/// A flag's clap default as JSON in the shape of its `kind`: a number for
/// `number`, a string for the rest, nothing for a boolean or an absent default.
fn default_value(arg: &Arg, kind: &str) -> Option<Value> {
    if kind == "boolean" {
        return None;
    }
    let first = arg.get_default_values().first()?.to_str()?;
    if kind == "number" {
        if let Ok(n) = first.parse::<i64>() {
            return Some(Value::Number(n.into()));
        }
    }
    Some(Value::String(first.to_owned()))
}

/// The SPEC §7 `kind` and its `choices` (an array for a dropdown, null else).
fn classify_kind(arg: &Arg) -> (&'static str, Value) {
    use std::any::TypeId;
    if matches!(
        arg.get_action(),
        ArgAction::SetTrue | ArgAction::SetFalse | ArgAction::Count
    ) {
        return ("boolean", Value::Null);
    }
    let parser = arg.get_value_parser();
    if let Some(pvs) = parser.possible_values() {
        let choices: Vec<Value> = pvs
            .map(|v| Value::String(v.get_name().to_owned()))
            .collect();
        if !choices.is_empty() {
            return ("dropdown", Value::Array(choices));
        }
    }
    let tid = parser.type_id();
    let numeric = [
        TypeId::of::<u8>(),
        TypeId::of::<u16>(),
        TypeId::of::<u32>(),
        TypeId::of::<u64>(),
        TypeId::of::<u128>(),
        TypeId::of::<usize>(),
        TypeId::of::<i8>(),
        TypeId::of::<i16>(),
        TypeId::of::<i32>(),
        TypeId::of::<i64>(),
        TypeId::of::<i128>(),
        TypeId::of::<isize>(),
    ]
    .iter()
    .any(|t| tid == *t);
    if numeric {
        return ("number", Value::Null);
    }
    if tid == TypeId::of::<std::path::PathBuf>() {
        return ("path", Value::Null);
    }
    ("text", Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_three_tables_are_empty_for_mt() {
        for t in [CLI_ONLY_FLAGS, SECRET_FLAGS, SECRET_POSITIONALS] {
            assert_eq!(t.len(), 0);
        }
    }

    #[test]
    fn hidden_args_and_verbs_are_skipped() {
        let root = Command::new("mt")
            .subcommand(
                Command::new("shown")
                    .arg(Arg::new("vis").long("vis"))
                    .arg(Arg::new("gone").long("gone").hide(true))
                    .arg(Arg::new("hidden-pos").hide(true)),
            )
            .subcommand(Command::new("gone").hide(true))
            .subcommand(Command::new("gui-schema"));
        let v = build_schema(&root);
        assert_eq!(v["subcommands"].as_array().unwrap().len(), 1, "{v}");
        assert_eq!(v["subcommands"][0]["flags"][0]["name"], "--vis");
        assert_eq!(v["subcommands"][0]["flags"].as_array().unwrap().len(), 1);
        assert!(
            v["subcommands"][0]["positionals"]
                .as_array()
                .unwrap()
                .is_empty()
        );
    }
}
