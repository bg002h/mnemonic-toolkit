//! SPEC_versioning v0.1 section 5: only a showing command may allow an unknown
//! field. In this repository those are `md decode` and `md inspect`.

use std::path::Path;

fn settings(dir: &Path, out: &mut Vec<String>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let path = e.unwrap().path();
        if path.is_dir() {
            settings(&path, out);
        } else if path.extension().is_some_and(|x| x == "rs") {
            let source = std::fs::read_to_string(&path).unwrap();
            for part in source.split("allow_unknown_fields").skip(1) {
                let part = part.trim_start();
                if let Some(value) = part.strip_prefix('=').or_else(|| part.strip_prefix(':')) {
                    if matches!(
                        value
                            .trim_start()
                            .split([',', ';', '}'])
                            .next()
                            .unwrap()
                            .trim(),
                        "false" | "bool"
                    ) {
                        continue;
                    }
                    out.push(path.file_name().unwrap().to_string_lossy().into_owned());
                }
            }
        }
    }
}

#[test]
fn versioning_md_show_callers_are_the_listed_ones() {
    // The default refuses; fails to build without the option.
    assert!(!md_codec::DecodeOpts::default().allow_unknown_fields);
    assert!(!md_codec::DecodeOpts::partial().allow_unknown_fields);
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut found = Vec::new();
    settings(&crates.join("md-codec/src"), &mut found);
    settings(&crates.join("md-cli/src"), &mut found);
    found.sort();
    assert_eq!(found, ["decode.rs", "inspect.rs"]);
}
