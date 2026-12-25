// Also included by tests/versioning.rs. Keep this test std-only so a
// docs-only job can run the same checks without building the toolkit.
/// The texts of SPEC section 4 that go away, `mr1l`, and F-642's advice.
const OLD_TEXTS: [&str; 12] = [
    "wire-format version mismatch",
    "reserved-not-emitted: unsupported version",
    "reserved bits set in bytecode header",
    "reserved-prefix byte was",
    "unknown wire version",
    "unknown mr version",
    "chunk format version",
    "is reserved and never written",
    "which no mr1 card or chunk begins with",
    "cannot read wire version",
    "no md release reads wire",
    "mr1l",
];

/// The data symbols at the start of `text`, counted.
fn symbols(text: &str) -> usize {
    text.chars()
        .take_while(|c| "qpzry9x8gf2tvdw0s3jn54khce6mua7l".contains(*c))
        .count()
}

/// The first run of an old `md1`/`mr1` string (R66): a first character other
/// than `p`, then 13 or more. A string written in groups is one string: at
/// least two symbols against the prefix, then groups of one length (4 or more;
/// the last may be shorter) after one space or one dash each.
fn old_string(line: &str) -> Option<&str> {
    for hrp in ["md1", "mr1"] {
        for (i, _) in line.match_indices(hrp) {
            let before = line[..i].chars().next_back();
            if before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
                continue;
            }
            let rest = &line[i + 3..];
            let mut data = symbols(rest);
            let mut end = data;
            if data >= 2 {
                let mut group = 0;
                while let Some(next) = rest[end..].strip_prefix([' ', '-']) {
                    let n = symbols(next);
                    let cut = next[n..].starts_with(|c: char| c.is_ascii_alphanumeric());
                    if cut || n == 0 || (group == 0 && n < 4) || (group != 0 && n > group) {
                        break;
                    }
                    let short = group != 0 && n < group;
                    group = group.max(n);
                    data += n;
                    end += 1 + n;
                    if short {
                        break;
                    }
                }
            }
            if data >= 14 && !rest.starts_with('p') {
                return Some(&line[i..i + 3 + end]);
            }
        }
    }
    None
}

fn text_files(dir: &std::path::Path, into: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            // R66: changelogs and reports are history.
            if !matches!(
                name.as_str(),
                "target" | "build" | "node_modules" | ".git" | "agent-reports"
            ) {
                text_files(&path, into);
            }
        } else if !name.starts_with("CHANGELOG") {
            into.push(path);
        }
    }
}

#[test]
fn versioning_manuals_have_no_old_text() {
    let repo = || std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    // The search itself: whole and grouped old strings, not new ones or prose.
    for old in [
        "md1qqqgqqsst78pusrdvyn2t",
        "  md1fgdx lpqpq pm6jz cgsgz",
        "md1fg-dxlpq-pqpm6-jzcg",
        "mr1qqqgq qsst7 8pusr dvyn2",
    ] {
        assert!(old_string(old).is_some(), "{old}");
    }
    for read in [
        "md1pqqg qpssf l2l33 x0yhy",
        "md1 cards carry the template and keys",
        "md1-version-2-set",
    ] {
        assert_eq!(old_string(read), None, "{read}");
    }
    let mut files = Vec::new();
    for dir in [
        "docs/manual",
        "docs/manual-gui",
        "docs/technical-manual",
        "docs/quickstart",
    ] {
        text_files(&repo().join(dir), &mut files);
    }
    assert!(files.len() > 50);
    // The places not checked, each with why. A place with no old string any
    // more fails the test, so that its skip goes away.
    const SKIPPED: [(&str, &str); 1] = [(
        "docs/technical-manual/transcripts/md-codec-api-roundtrip.out",
        "its crate is pinned to release tags, moved with the seven tags",
    )];
    let mut skipped_hits = [0usize; SKIPPED.len()];
    let mut hits = Vec::new();
    for f in files {
        let skip = SKIPPED
            .iter()
            .position(|(place, _)| f.starts_with(repo().join(place)));
        let Ok(text) = std::fs::read_to_string(&f) else {
            continue;
        };
        for (n, line) in text.lines().enumerate() {
            let old = OLD_TEXTS
                .iter()
                .copied()
                .find(|t| line.contains(t))
                .or_else(|| old_string(line));
            if let Some(old) = old {
                match skip {
                    Some(i) => skipped_hits[i] += 1,
                    None => hits.push(format!("{}:{}: {old}", f.display(), n + 1)),
                }
            }
        }
    }
    assert!(hits.is_empty(), "{} hits\n{}", hits.len(), hits.join("\n"));
    for ((place, why), found) in SKIPPED.iter().zip(skipped_hits) {
        assert!(
            found > 0,
            "{place} has no old string any more: take its skip away (it was skipped: {why})"
        );
    }
}
