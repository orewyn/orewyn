//! Every Rust file is compiled: a file that no `mod` names is code that nothing builds,
//! checks or tests
//! ([ADR-0759](../../../../../../docs/adr/ADR-0759-refuse-twin-functions-repeated-allows-and-unreached-files.md)).

use super::modules::Tree;
use super::sources::Source;

/// The folders whose files cargo or a test compiles one by one.
const ROOTS: [&str; 5] = ["bin", "tests", "benches", "examples", "fuzz_targets"];

/// Reports each file that is no root of a crate and that nothing names.
pub(super) fn check(sources: &[Source], problems: &mut Vec<String>) {
    let tree = Tree::new(sources);
    for Source { path, .. } in sources.iter().filter(|s| s.is_hand_written()) {
        if !is_root(path) && tree.parents(path).is_empty() && !is_named(sources, path) {
            problems.push(format!(
                "{path}: no `mod` names this file, so nothing compiles it: name it in the module \
                 above it, or remove it"
            ));
        }
    }
}

/// Whether cargo compiles the file without a `mod`: the root of a crate, a build script,
/// an example in a folder of examples, or a case of the compile-fail tests.
fn is_root(path: &str) -> bool {
    let mut parts = path.rsplit('/');
    let file = parts.next().unwrap_or(path);
    let folder = parts.next().unwrap_or_default();
    ["lib.rs", "main.rs", "build.rs"].contains(&file)
        || ROOTS.contains(&folder)
        || parts.next() == Some("examples")
        || path.contains("/tests/ui/")
}

/// Whether a string in the code ends with the name of the file, as a `#[path]` or an
/// `include_str!` does.
fn is_named(sources: &[Source], path: &str) -> bool {
    let file = path.rsplit('/').next().unwrap_or(path);
    let ends = [format!("/{file}\""), format!("\"{file}\"")];
    sources
        .iter()
        .any(|s| ends.iter().any(|end| s.text.contains(end)))
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn a_file_that_nothing_names_is_a_problem() {
        let found = problems(&[("a/src/lib.rs", "mod b;\n"), ("a/src/c.rs", "")]);
        assert_eq!(found.len(), 1);
        assert!(found[0].starts_with("a/src/c.rs: no `mod` names this file"));
    }

    #[test]
    fn a_module_a_root_and_a_file_named_in_a_string_are_reached() {
        let lib = "mod b;\n#[path = \"other/c.rs\"]\nmod c;\nconst D: &str = \
                   include_str!(\"d.rs\");\n";
        assert!(
            problems(&[
                ("a/src/lib.rs", lib),
                ("a/src/b.rs", ""),
                ("a/src/other/c.rs", ""),
                ("a/src/d.rs", ""),
                ("a/build.rs", ""),
                ("a/src/bin/tool.rs", ""),
                ("a/tests/ui/deep/case.rs", ""),
                ("a/benches/speed.rs", ""),
                ("a/examples/tools/dump.rs", ""),
            ])
            .is_empty()
        );
    }
}
