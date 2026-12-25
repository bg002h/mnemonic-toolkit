//! Runs the Rust blocks of `crates/md-codec/README.md` as doctests (bh-md-I11), and keeps the
//! README's dependency pin in step with the crate version.

/// Carrier for the README doctests: `cargo test --doc` compiles and runs each ```` ```rust ````
/// block of the README.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct ReadmeDoctests;

#[cfg(test)]
mod tests {
    /// The quickstart pins a git release tag (crates.io lags this crate), so the pin
    /// must name a tag of this crate's exact version.
    #[test]
    fn i11_readme_dependency_pin_matches_crate_version() {
        let pin = format!(
            "md-codec = {{ git = \"https://github.com/bg002h/descriptor-mnemonic\", tag = \"md-codec-v{}\"",
            env!("CARGO_PKG_VERSION")
        );
        let readme = include_str!("../README.md");
        let pins: Vec<_> = readme
            .lines()
            .filter(|s| s.starts_with("md-codec = "))
            .collect();
        assert!(!pins.is_empty());
        for row in pins {
            assert!(row.starts_with(&pin), "README quickstart must pin {pin}");
        }
    }
}

// The negative doctest must fail on the deprecated call, not an unrelated typo.
#[cfg(test)]
#[test]
fn deprecated_render_doctests_share_the_checked_call() {
    // A Windows checkout can hold `encode.rs` with CRLF line ends.
    let source = include_str!("encode.rs").replace("\r\n", "\n");
    let doc = source
        .split_once("/// Calling it is a `deprecated` warning:")
        .unwrap();
    let valid = doc
        .0
        .rsplit_once("/// #[allow(deprecated)]")
        .unwrap()
        .1
        .trim()
        .lines()
        .next()
        .unwrap();
    let bad = doc
        .1
        .split_once("/// ```compile_fail")
        .unwrap()
        .1
        .split_once("/// ```")
        .unwrap()
        .0
        .trim();
    assert_eq!(bad, format!("/// #![deny(deprecated)]\n{valid}"));
}
