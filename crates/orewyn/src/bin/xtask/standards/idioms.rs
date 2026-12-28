//! A question has one form: whether a collection is empty is `is_empty()`, and how many
//! it holds is `len()`, also for a collection of our own
//! ([ADR-0759](../../../../../../docs/adr/ADR-0759-refuse-twin-functions-repeated-allows-and-unreached-files.md)).
//!
//! Clippy sees the long form on the collections of the standard library only.

use super::sources::Source;

/// Each long form, and what to write for it.
const LONG: [(&str, &str); 3] = [
    (".iter().next().is_none()", "is_empty()"),
    (".iter().next().is_some()", "!x.is_empty()"),
    (".iter().count()", "len()"),
];

/// This file, which names the long forms.
const OWN: &str = "standards/idioms.rs";

/// Reports each long form, also one that rustfmt broke over up to three lines.
pub(super) fn check(sources: &[Source], problems: &mut Vec<String>) {
    let read = |s: &&Source| s.is_hand_written() && !s.path.ends_with(OWN);
    for Source { path, text } in sources.iter().filter(read) {
        let lines: Vec<&str> = text.lines().map(str::trim).collect();
        for (index, line) in lines.iter().enumerate() {
            let before = lines[index.saturating_sub(2)..index].concat();
            let with = format!("{before}{line}");
            for (long, short) in LONG {
                if with.contains(long) && !before.contains(long) && !line.starts_with("//") {
                    problems.push(format!(
                        "{path}:{}: write `{short}` for `{long}`, and give the collection that \
                         method if it has none",
                        index + 1
                    ));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn problems(text: &str) -> Vec<String> {
        let sources = [Source {
            path: "a/src/a.rs".to_owned(),
            text: text.to_owned(),
        }];
        let mut problems = Vec::new();
        check(&sources, &mut problems);
        problems
    }

    #[test]
    fn a_long_form_is_one_problem_also_over_several_lines() {
        let found = problems("let none = set.iter().next().is_none();\n");
        assert_eq!(found.len(), 1);
        assert!(found[0].starts_with("a/src/a.rs:1: write `is_empty()`"));
        let broken = "let n = self\n    .chunks\n    .falls\n    .iter()\n    .count();\n";
        let found = problems(broken);
        assert_eq!(found.len(), 1);
        assert!(found[0].starts_with("a/src/a.rs:5: write `len()`"));
    }

    #[test]
    fn the_short_form_a_filter_and_a_comment_are_no_problem() {
        assert!(problems("let none = set.is_empty();\n").is_empty());
        assert!(problems("let n = set.iter().filter(|x| x.is_some()).count();\n").is_empty());
        assert!(problems("// Not `set.iter().count()`.\n").is_empty());
    }
}
