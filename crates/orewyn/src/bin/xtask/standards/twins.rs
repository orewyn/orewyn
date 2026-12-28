//! A function is written once: two functions of a crate with the same body are one
//! function that both callers use
//! ([ADR-0759](../../../../../../docs/adr/ADR-0759-refuse-twin-functions-repeated-allows-and-unreached-files.md)).
//!
//! The copy check sees twelve equal lines. Most copies are shorter: a helper that a
//! second file writes again under another name. Bodies are compared line by line as the
//! copy check compares lines, and the name and the signature do not count. The code of a
//! crate and its tests are compared apart: a test may not copy a helper of another test,
//! but it may state again what the code states.

use std::collections::BTreeMap;

use anyhow::{Context, Result};
use syn::visit::{self, Visit};
use syn::{Block, ImplItemFn, ItemFn, Signature, TraitItemFn};

use super::copies::counts;
use super::sources::Source;

/// How many lines of code a body has at least to be a twin.
const TWIN: usize = 3;

/// Starts the mark on the line above a twin that has to stay:
/// `// twin: why the two are not one`.
const MARK: &str = "// twin: ";

/// Reports each function of the crate in `dir` whose body an earlier one has, and each
/// mark without one.
pub(super) fn check(sources: &[Source], dir: &str, problems: &mut Vec<String>) -> Result<()> {
    let src = format!("{dir}src/");
    let code = |s: &&Source| s.path.starts_with(&src) && !s.is_test();
    let tests = |s: &&Source| s.path.starts_with(dir) && s.is_test();
    let own = sources.iter().filter(|s| s.is_hand_written());
    compare(own.clone().filter(code), problems)?;
    compare(own.filter(tests), problems)
}

/// Reports the twins among the functions of `sources`.
fn compare<'a>(
    sources: impl Iterator<Item = &'a Source>,
    problems: &mut Vec<String>,
) -> Result<()> {
    let mut first_seen: BTreeMap<_, (&str, String, usize)> = BTreeMap::new();
    for Source { path, text } in sources {
        let lines: Vec<&str> = text.lines().collect();
        // The tests stand at the end of a file.
        let end = lines.iter().position(|line| *line == "#[cfg(test)]");
        let mut functions = Functions(Vec::new());
        functions.visit_file(&syn::parse_file(text).with_context(|| format!("parsing {path}"))?);
        for f in functions.0 {
            if end.is_some_and(|end| f.line > end) {
                continue;
            }
            let above = f.line.checked_sub(2).and_then(|i| lines.get(i));
            let mark = above.and_then(|line| line.trim_start().strip_prefix(MARK));
            let body = body_of(&lines, &f);
            let twin = first_seen.get(&body).filter(|_| body.len() >= TWIN);
            problems.extend(problem(path, &f, twin, mark));
            first_seen
                .entry(body)
                .or_insert((path.as_str(), f.name, f.line));
        }
    }
    Ok(())
}

/// The lines of the body of `f` that count.
fn body_of<'a>(lines: &[&'a str], f: &Function) -> Vec<&'a str> {
    let body = lines.get(f.opens..f.closes.saturating_sub(1));
    let code = body.unwrap_or_default().iter().map(|line| line.trim());
    code.filter(|line| counts(line)).collect()
}

/// What is wrong with the function `f`, given the first function with its body and the
/// text of its mark.
fn problem(
    path: &str,
    f: &Function,
    twin: Option<&(&str, String, usize)>,
    mark: Option<&str>,
) -> Option<String> {
    let Function { name, line, .. } = f;
    match (twin, mark) {
        (Some((other, first, at)), None | Some("")) => Some(format!(
            "{path}:{line}: `{name}` has the body of `{first}` ({other}:{at}): keep one of them, \
             or say why not on the line above, `{MARK}<reason>`"
        )),
        (None, Some(_)) => Some(format!(
            "{path}:{line}: `{name}` has the body of no function before it: remove its mark \
             `{MARK}`"
        )),
        _ => None,
    }
}

/// One function: its name and the lines of its name and of its braces, counted from 1.
struct Function {
    name: String,
    line: usize,
    opens: usize,
    closes: usize,
}

/// Finds the functions of a file, also those inside others.
struct Functions(Vec<Function>);

impl Functions {
    fn add(&mut self, signature: &Signature, block: &Block) {
        let braces = block.brace_token.span;
        self.0.push(Function {
            name: signature.ident.to_string(),
            line: signature.ident.span().start().line,
            opens: braces.open().start().line,
            closes: braces.close().start().line,
        });
    }
}

impl<'ast> Visit<'ast> for Functions {
    fn visit_item_fn(&mut self, f: &'ast ItemFn) {
        self.add(&f.sig, &f.block);
        visit::visit_item_fn(self, f);
    }

    fn visit_impl_item_fn(&mut self, f: &'ast ImplItemFn) {
        self.add(&f.sig, &f.block);
        visit::visit_impl_item_fn(self, f);
    }

    fn visit_trait_item_fn(&mut self, f: &'ast TraitItemFn) {
        if let Some(block) = &f.default {
            self.add(&f.sig, block);
        }
        visit::visit_trait_item_fn(self, f);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: &str = "    let sum = a + b;\n    let twice = sum * 2;\n    twice - 1\n";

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
        check(&sources, "a/", &mut problems).unwrap();
        problems
    }

    fn function(above: &str, name: &str, body: &str) -> String {
        format!("{above}fn {name}(a: u8, b: u8) -> u8 {{\n{body}}}\n")
    }

    #[test]
    fn a_second_function_with_the_body_of_the_first_is_a_problem() {
        let first = function("", "first", BODY);
        let second = function(
            "/// Another name.\n",
            "second",
            &format!("    // Why.\n{BODY}"),
        );
        let found = problems(&[("a/src/a.rs", &first), ("a/src/b.rs", &second)]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].starts_with(
                "a/src/b.rs:2: `second` has the body of `first` (a/src/a.rs:1): keep one of them"
            ),
            "{found:?}"
        );
        let method = format!("impl A {{\n{}}}\n", second.replace('\n', "\n    "));
        assert_eq!(
            problems(&[("a/src/a.rs", &first), ("a/src/b.rs", &method)]).len(),
            1
        );
        assert_eq!(
            problems(&[("a/tests/it/a.rs", &first), ("a/tests/it/b.rs", &second)]).len(),
            1
        );
    }

    #[test]
    fn a_short_body_a_test_of_the_code_and_another_crate_are_no_twins() {
        let first = function("", "first", BODY);
        let short = function("", "short", "    let sum = a + b;\n    sum * 2\n");
        assert!(problems(&[("a/src/a.rs", &short), ("a/src/b.rs", &short)]).is_empty());
        for other in ["a/tests/it/a.rs", "a/src/tests.rs", "b/src/a.rs"] {
            assert!(problems(&[("a/src/a.rs", &first), (other, &first)]).is_empty());
        }
        let in_tests = format!("#[cfg(test)]\nmod tests {{\n{first}}}\n");
        assert!(problems(&[("a/src/a.rs", &first), ("a/src/b.rs", &in_tests)]).is_empty());
    }

    #[test]
    fn a_mark_needs_a_reason_and_a_twin() {
        let first = function("", "first", BODY);
        let with = |mark: &str| {
            let marked = function(&format!("{mark}\n"), "second", BODY);
            problems(&[("a/src/a.rs", &first), ("a/src/b.rs", &marked)]).len()
        };
        assert_eq!(with("// twin: the two types have no trait in common"), 0);
        assert_eq!(with("// twin: "), 1);
        let alone = function("// twin: of nothing\n", "alone", BODY);
        let found = problems(&[("a/src/a.rs", &alone)]);
        assert_eq!(found.len(), 1);
        assert!(found[0].contains("has the body of no function before it"));
    }
}
