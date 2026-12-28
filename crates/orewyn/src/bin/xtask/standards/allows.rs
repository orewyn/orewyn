//! A lint is allowed once: a file does not repeat an `allow` that a module above it
//! states for all that is inside it
//! ([ADR-0759](../../../../../../docs/adr/ADR-0759-refuse-twin-functions-repeated-allows-and-unreached-files.md)).
//!
//! Only the attributes of a whole file count, `#![allow(...)]` and `#![expect(...)]`,
//! and only a lint that the module above names itself, not through a group.

use std::collections::BTreeSet;

use super::modules::Tree;
use super::sources::Source;

/// Reports each lint that a file allows or expects although every module that declares
/// the file allows it already.
pub(super) fn check(sources: &[Source], problems: &mut Vec<String>) {
    let tree = Tree::new(sources);
    for source in sources.iter().filter(|s| s.is_hand_written()) {
        let above = allowed_above(&tree, &source.path);
        if above.is_empty() {
            continue;
        }
        for level in levels(&source.text) {
            if above.contains(level.lint) {
                problems.push(format!(
                    "{}:{}: a module above allows `{}` already: remove it here",
                    source.path, level.line, level.lint
                ));
            }
        }
    }
}

/// The lints that the modules above the file in `path` allow, whichever of them
/// declares it. A file that a `#[path]` names may stand in a crate that allows less.
fn allowed_above<'a>(tree: &Tree<'a>, path: &str) -> BTreeSet<&'a str> {
    if tree.is_included(path) {
        return BTreeSet::new();
    }
    let mut parents = tree.parents(path).into_iter().map(|parent| {
        let mut allowed = allowed_above(tree, &parent.path);
        allowed.extend(
            levels(&parent.text)
                .into_iter()
                .filter(|level| level.allows)
                .map(|level| level.lint),
        );
        allowed
    });
    let Some(first) = parents.next() else {
        return BTreeSet::new();
    };
    parents.fold(first, |all, next| {
        all.intersection(&next).copied().collect()
    })
}

/// One lint in an attribute of a whole file.
struct Level<'a> {
    lint: &'a str,
    line: usize,
    /// Whether it is an `allow`, and not an `expect`.
    allows: bool,
}

/// The lints that the file allows or expects for all of itself.
fn levels(text: &str) -> Vec<Level<'_>> {
    let mut found = Vec::new();
    // Whether the lines are inside an attribute, and whether it is an `allow`.
    let mut inside = None;
    for (index, line) in text.lines().enumerate() {
        let mut rest = line;
        if let Some(lints) = line.strip_prefix("#![allow(") {
            (inside, rest) = (Some(true), lints);
        } else if let Some(lints) = line.strip_prefix("#![expect(") {
            (inside, rest) = (Some(false), lints);
        }
        let Some(allows) = inside else {
            continue;
        };
        let (lints, ends) = match rest.split_once("reason") {
            Some((lints, _)) => (lints, true),
            None => (rest, rest.trim_end().ends_with(")]")),
        };
        found.extend(
            lints
                .split(',')
                .map(|lint| lint.trim().trim_end_matches(")]"))
                .filter(|lint| !lint.is_empty())
                .map(|lint| Level {
                    lint,
                    line: index + 1,
                    allows,
                }),
        );
        if ends {
            inside = None;
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOT: &str = "#![allow(\n    clippy::unwrap_used,\n    clippy::panic,\n    reason = \
                        \"a test, which panics\"\n)]\nmod a;\nmod b;\n";

    fn problems(files: &[(&str, &str)]) -> Vec<String> {
        let sources: Vec<Source> = files
            .iter()
            .map(|(path, text)| Source {
                path: (*path).to_owned(),
                text: (*text).to_owned(),
            })
            .collect();
        let mut problems = Vec::new();
        check(&sources, &mut problems);
        problems
    }

    #[test]
    fn a_lint_that_the_root_allows_is_not_allowed_again_below_it() {
        let again = "//! A test.\n#![allow(clippy::unwrap_used, reason = \"tests\")]\nmod c;\n";
        let deep = "#![expect(\n    clippy::cast_lossless,\n    clippy::panic,\n    reason = \
                    \"a test\"\n)]\n";
        let found = problems(&[
            ("a/tests/it/main.rs", ROOT),
            ("a/tests/it/a.rs", again),
            ("a/tests/it/a/c.rs", deep),
        ]);
        assert_eq!(
            found,
            [
                "a/tests/it/a.rs:2: a module above allows `clippy::unwrap_used` already: remove \
                 it here",
                "a/tests/it/a/c.rs:3: a module above allows `clippy::panic` already: remove it \
                 here",
            ]
        );
    }

    #[test]
    fn another_lint_another_crate_and_an_expect_above_are_no_repeat() {
        let other = "#![allow(dead_code, reason = \"each test uses some\")]\n";
        let same = "#![allow(clippy::panic, reason = \"tests\")]\n";
        let expects = ROOT.replace("allow", "expect");
        assert!(problems(&[("a/tests/it/main.rs", ROOT), ("a/tests/it/a.rs", other)]).is_empty());
        assert!(problems(&[("a/tests/it/main.rs", ROOT), ("b/tests/it/a.rs", same)]).is_empty());
        assert!(problems(&[("a/tests/it/main.rs", ROOT), ("a/tests/it/c.rs", same)]).is_empty());
        assert!(
            problems(&[("a/tests/it/main.rs", &expects), ("a/tests/it/a.rs", same)]).is_empty()
        );
    }

    #[test]
    fn a_file_that_a_path_names_and_those_below_it_may_repeat_the_root() {
        let bench = "#[path = \"../tests/it/a.rs\"]\nmod a;\n";
        let helper = "#![allow(clippy::panic, reason = \"also a bench\")]\nmod c;\n";
        let below = "#![allow(clippy::unwrap_used, reason = \"also a bench\")]\n";
        let files = [
            ("a/tests/it/main.rs", ROOT),
            ("a/benches/speed.rs", bench),
            ("a/tests/it/a.rs", helper),
            ("a/tests/it/a/c.rs", below),
        ];
        assert!(problems(&files).is_empty());
        let again = "#![allow(clippy::panic, reason = \"also a bench\")]\n";
        assert_eq!(
            problems(&[files[1], files[2], ("a/tests/it/a/c.rs", again)]).len(),
            1
        );
    }

    #[test]
    fn a_file_with_two_parents_repeats_only_what_both_allow() {
        let lib = "#![allow(clippy::panic, reason = \"a tool\")]\nmod a;\n";
        let main = "mod a;\n";
        let same = "#![allow(clippy::panic, reason = \"a tool\")]\n";
        let both = [
            ("a/src/lib.rs", lib),
            ("a/src/main.rs", main),
            ("a/src/a.rs", same),
        ];
        assert!(problems(&both).is_empty());
        assert_eq!(
            problems(
                &both[..1]
                    .iter()
                    .chain(&both[2..])
                    .copied()
                    .collect::<Vec<_>>()
            )
            .len(),
            1
        );
    }
}
