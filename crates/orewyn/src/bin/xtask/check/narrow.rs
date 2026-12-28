//! The tests of a change, for `cargo xtask check --changed`: the whole suite of
//! each changed crate, and for `orewyn` the tests written in or beside each
//! changed file. The crate that depends on a changed one is linted but not tested
//! ([ADR-0732](../../../../../../docs/adr/ADR-0732-the-full-suite-runs-nightly.md)).
//! The rules read only paths and file text, so a change always selects the same.

use std::collections::BTreeSet;
use std::path::Path;

use super::graph::Graph;

mod whole;

// ponytail: its suite takes about 70 minutes on one runner, so it runs only what
// is beside a changed file. Delete this once its tests moved out into the crates.
const LARGE: &str = "orewyn";

/// What the selection asks of the checkout.
pub(super) trait Files {
    /// The text of the file at `path`, empty if it is gone.
    fn text(&self, path: &str) -> String;
    /// The Rust files under the folder `dir`, which ends in `/`.
    fn under(&self, dir: &str) -> Vec<String>;
    fn exists(&self, path: &str) -> bool;
}

/// The files of the checkout at this root.
pub(super) struct Checkout<'a>(pub(super) &'a Path);

impl Files for Checkout<'_> {
    fn text(&self, path: &str) -> String {
        std::fs::read_to_string(self.0.join(path)).unwrap_or_default()
    }

    fn under(&self, dir: &str) -> Vec<String> {
        let mut found = Vec::new();
        let mut folders = vec![dir.to_owned()];
        while let Some(folder) = folders.pop() {
            let Ok(entries) = std::fs::read_dir(self.0.join(&folder)) else {
                continue;
            };
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if entry.path().is_dir() {
                    folders.push(format!("{folder}{name}/"));
                } else if entry.path().extension().is_some_and(|e| e == "rs") {
                    found.push(format!("{folder}{name}"));
                }
            }
        }
        found.sort();
        found
    }

    fn exists(&self, path: &str) -> bool {
        self.0.join(path).exists()
    }
}

/// The tests to run: the targets to build and a nextest filter for them.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Tests {
    pub(super) packages: BTreeSet<String>,
    /// Cargo target arguments: `--lib`, `--bin=name`, `--test=name`.
    pub(super) targets: BTreeSet<String>,
    /// Nextest filter expressions, one of which a test must match.
    pub(super) filters: BTreeSet<String>,
    /// Source files whose doc tests run.
    pub(super) docs: BTreeSet<String>,
}

/// The tests of `changed`, paths relative to the root.
pub(super) fn select(changed: &[&str], graph: &Graph, files: &dyn Files) -> Tests {
    let mut tests = Tests::default();
    for path in changed {
        tests_of(&mut tests, graph, files, path);
    }
    tests
}

/// The tests that one changed path asks for.
fn tests_of(tests: &mut Tests, graph: &Graph, files: &dyn Files, path: &str) {
    if let Some(plugin) = path.strip_prefix("test/plugins/") {
        let name = plugin.split_once('/').map_or(plugin, |p| p.0);
        return naming(tests, graph, files, &format!("\"{name}\""));
    }
    let Some((name, member)) = graph.iter().find(|(_, m)| path.starts_with(&m.dir)) else {
        return whole::readers(tests, graph, path);
    };
    if name != LARGE {
        if !is_markdown(path) {
            whole::suite(tests, graph, name, member);
        }
        return;
    }
    let inside = &path[member.dir.len()..];
    if let Some(rest) = inside.strip_prefix("src/") {
        source(tests, name, member.lib, rest);
        if member.lib && !rest.starts_with("bin/") && has_doc_test(&files.text(path)) {
            tests.docs.insert(path.to_owned());
        }
    } else if let Some(rest) = inside.strip_prefix("tests/") {
        integration(tests, name, &member.dir, rest, files);
    }
}

/// A file under `src/`: the unit tests of its module and of the `tests` modules in it.
fn source(tests: &mut Tests, package: &str, lib: bool, rest: &str) {
    let (target, kind, rest) = match rest.strip_prefix("bin/").map(|r| r.split_once('/')) {
        Some(Some((bin, inner))) => (format!("--bin={bin}"), format!("binary({bin})"), inner),
        Some(None) => {
            let bin = rest.trim_start_matches("bin/").trim_end_matches(".rs");
            (format!("--bin={bin}"), format!("binary({bin})"), "main.rs")
        }
        None if lib => ("--lib".to_owned(), "kind(lib)".to_owned(), rest),
        None => (format!("--bin={package}"), "kind(bin)".to_owned(), rest),
    };
    let module = module(rest);
    let prefix = if module.is_empty() {
        String::new()
    } else {
        format!("{module}::")
    };
    let filter = format!("{kind} & test(/^{prefix}(\\w*tests\\w*::|[^:]+$)/)");
    add(tests, package, target, &filter);
}

/// The module path of a source file, or of the folder of another file.
fn module(rest: &str) -> String {
    let (trimmed, source) = match rest.strip_suffix(".rs") {
        Some(trimmed) => (trimmed, true),
        None => (rest.rsplit_once('/').map_or("", |p| p.0), false),
    };
    let mut parts: Vec<&str> = trimmed.split('/').filter(|p| !p.is_empty()).collect();
    let root = source && parts.len() == 1 && matches!(parts[0], "lib" | "main");
    if root || (source && parts.last() == Some(&"mod")) {
        parts.pop();
    }
    parts.join("::")
}

/// A file under `tests/`: its own module, or the modules that use a helper.
fn integration(tests: &mut Tests, package: &str, dir: &str, rest: &str, files: &dyn Files) {
    let Some((target, inner)) = rest.split_once('/') else {
        // `tests/<target>.rs` is a whole test binary.
        if let Some(target) = rest.strip_suffix(".rs") {
            let filter = format!("binary({target})");
            add(tests, package, format!("--test={target}"), &filter);
        }
        return;
    };
    if !files.exists(&format!("{dir}tests/{target}/main.rs")) {
        // Data beside the test binaries, such as `tests/redstone/cases/`.
        let filter = format!("kind(test) & test(/(^|::){target}::/)");
        add(tests, package, "--tests".to_owned(), &filter);
        return;
    }
    if inner == "main.rs" {
        return;
    }
    let root = format!("{dir}tests/{target}/");
    let path = format!("{root}{inner}");
    let is_rust = Path::new(inner).extension().is_some_and(|e| e == "rs");
    if is_rust && !files.text(&path).contains("test]") {
        // Code that used a deleted or moved helper changed to compile, and
        // that change selects its tests.
        if !files.exists(&path) {
            return;
        }
        let helper = module(inner);
        let stem = helper.rsplit("::").next().unwrap_or_default();
        let used = format!("{stem}::");
        for user in files.under(&root) {
            let text = files.text(&user);
            if user != path && text.contains("test]") && text.contains(&used) {
                binary(tests, package, target, &module(&user[root.len()..]));
            }
        }
        return;
    }
    binary(tests, package, target, &module(inner));
}

/// Every test module that has `needle` in its text.
fn naming(tests: &mut Tests, graph: &Graph, files: &dyn Files, needle: &str) {
    for (name, member) in graph {
        let root = format!("{}tests/", member.dir);
        for path in files.under(&root) {
            let Some((target, inner)) = path[root.len()..].split_once('/') else {
                continue;
            };
            if inner != "main.rs" && files.text(&path).contains(needle) {
                binary(tests, name, target, &module(inner));
            }
        }
    }
}

fn binary(tests: &mut Tests, package: &str, target: &str, module: &str) {
    if !module.is_empty() {
        let filter = format!("binary({target}) & test(/^{module}::/)");
        add(tests, package, format!("--test={target}"), &filter);
    }
}

fn add(tests: &mut Tests, package: &str, target: String, filter: &str) {
    tests.packages.insert(package.to_owned());
    tests.targets.insert(target);
    tests
        .filters
        .insert(format!("(package({package}) & {filter})"));
}

pub(super) fn is_markdown(path: &str) -> bool {
    Path::new(path).extension().is_some_and(|e| e == "md")
}

fn has_doc_test(text: &str) -> bool {
    text.lines()
        .map(str::trim_start)
        .any(|line| (line.starts_with("///") || line.starts_with("//!")) && line.contains("```"))
}

#[cfg(test)]
mod tests;
