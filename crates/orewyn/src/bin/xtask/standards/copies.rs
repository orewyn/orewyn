//! Code is written once: a block of it that stands in two places of a crate
//! moves to a function that both call
//! ([ADR-0539](../../../../../../docs/adr/ADR-0539-refuse-copied-and-unused-code.md)).
//!
//! Lines are compared without their indentation. Comments, attributes, imports
//! and lines of punctuation do not count, nor do tests: a test that reads from
//! top to bottom may repeat its setup.

use std::collections::BTreeMap;

use super::sources::Source;

/// How many equal lines of code in a row are a copy.
const COPY: usize = 12;

/// Starts the mark on the line above a copy that has to stay:
/// `// copy: why the two are not one`.
const MARK: &str = "// copy: ";

/// Reports each copied block of the crate in `dir`, and each mark without one.
pub(super) fn check(sources: &[Source], dir: &str, problems: &mut Vec<String>) {
    let src = format!("{dir}src/");
    let files: Vec<File<'_>> = sources
        .iter()
        .filter(|s| s.path.starts_with(&src) && s.is_hand_written() && !s.is_test())
        .map(File::new)
        .collect();
    let mut first_seen = BTreeMap::new();
    for (index, file) in files.iter().enumerate() {
        let mut marks = file.marks.clone();
        // The place that the window before this one copies.
        let mut before = None;
        for (at, window) in file.lines.windows(COPY).enumerate() {
            let code: Vec<&str> = window.iter().map(|line| line.text).collect();
            let (original, start) = *first_seen.entry(code).or_insert((index, at));
            // The window itself, or one that overlaps it in a run of equal lines.
            if original == index && at < start + COPY {
                before = None;
                continue;
            }
            let goes_on =
                before.is_some_and(|(o, s): (usize, usize)| (o, s + 1) == (original, start));
            before = Some((original, start));
            let number = window[0].number;
            if goes_on
                || marks
                    .remove(&number)
                    .is_some_and(|reason| !reason.is_empty())
            {
                continue;
            }
            let other = &files[original];
            problems.push(format!(
                "{}:{number}: {COPY} or more lines are a copy of {}:{}: share them in one \
                 function, or say why not on the line above, `{MARK}<reason>`",
                file.path, other.path, other.lines[start].number
            ));
        }
        problems.extend(
            marks
                .into_keys()
                .map(|line| format!("{}:{line}: is no copy: remove its mark `{MARK}`", file.path)),
        );
    }
}

/// The lines of one file that count.
struct File<'a> {
    path: &'a str,
    lines: Vec<Line<'a>>,
    /// The reason of each mark, by the number of the line of code below it.
    marks: BTreeMap<usize, &'a str>,
}

struct Line<'a> {
    number: usize,
    text: &'a str,
}

impl<'a> File<'a> {
    fn new(source: &'a Source) -> Self {
        let mut lines = Vec::new();
        let mut marks = BTreeMap::new();
        let mut mark = None;
        for (index, line) in source.text.lines().enumerate() {
            let text = line.trim();
            if text == "#[cfg(test)]" && line == text {
                // The tests stand at the end of a file.
                break;
            }
            if let Some(reason) = text.strip_prefix(MARK) {
                mark = Some(reason.trim());
            } else if counts(text) {
                let number = index + 1;
                marks.extend(mark.take().map(|reason| (number, reason)));
                lines.push(Line { number, text });
            }
        }
        Self {
            path: &source.path,
            lines,
            marks,
        }
    }
}

/// Whether a trimmed line is code that says something.
pub(super) fn counts(line: &str) -> bool {
    const PLAIN: [&str; 7] = [
        "//",
        "#[",
        "#![",
        "use ",
        "pub use ",
        "pub(crate) use ",
        "mod ",
    ];
    line.contains(|c: char| c.is_alphanumeric()) && !PLAIN.iter().any(|p| line.starts_with(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The problems of a crate `a` with these files.
    fn problems(files: &[(&str, &str)]) -> Vec<String> {
        let sources: Vec<Source> = files
            .iter()
            .map(|(path, text)| Source {
                path: (*path).to_owned(),
                text: (*text).to_owned(),
            })
            .collect();
        let mut problems = Vec::new();
        check(&sources, "a/", &mut problems);
        problems
    }

    /// `count` different lines of code.
    fn code(count: usize) -> String {
        let lines: Vec<_> = (0..count).map(|n| format!("    call({n});\n")).collect();
        lines.concat()
    }

    #[test]
    fn a_copied_block_is_one_problem_that_names_both_places() {
        let first = format!("fn a() {{\n{}}}\n", code(COPY + 5));
        let second = format!("fn b() {{\n    // Why.\n{}}}\n", code(COPY + 5));
        let found = problems(&[("a/src/a.rs", &first), ("a/src/b.rs", &second)]);
        assert_eq!(found.len(), 1);
        assert!(found[0].starts_with("a/src/b.rs:3: 12 or more lines are a copy of a/src/a.rs:2"));
    }

    #[test]
    fn a_short_block_a_test_and_another_crate_are_no_copies() {
        let short = code(COPY - 1);
        assert!(problems(&[("a/src/a.rs", &short), ("a/src/b.rs", &short)]).is_empty());
        let long = code(COPY);
        let in_tests = format!("#[cfg(test)]\nmod tests {{\n{long}}}\n");
        for other in ["a/src/tests.rs", "a/tests/it/a.rs", "b/src/a.rs"] {
            assert!(problems(&[("a/src/a.rs", &long), (other, &long)]).is_empty());
        }
        assert!(problems(&[("a/src/a.rs", &long), ("a/src/b.rs", &in_tests)]).is_empty());
    }

    #[test]
    fn a_run_of_equal_lines_does_not_copy_itself() {
        assert!(problems(&[("a/src/a.rs", &"    0,\n".repeat(COPY + 3))]).is_empty());
    }

    #[test]
    fn a_mark_needs_a_reason_and_a_copy() {
        let long = code(COPY);
        let with = |mark: &str| {
            let marked = format!("{mark}\n{long}");
            problems(&[("a/src/a.rs", &long), ("a/src/b.rs", &marked)]).len()
        };
        assert_eq!(with("// copy: two formats that change apart"), 0);
        assert!(with("// copy: ") > 0);
        let alone = format!("// copy: of nothing\n{long}");
        assert_eq!(problems(&[("a/src/a.rs", &alone)]).len(), 1);
    }
}
