//! The tests that a change can break, for `cargo xtask check --changed` and for
//! the shards of the merge queue. A crate that changed runs its whole suite, and
//! so does every crate that depends on it. A change to a test, or to a file that
//! tests read, runs the test modules that reach it. A path that no rule knows
//! runs every test
//! ([ADR-2654](../../../../../../docs/adr/ADR-2654-a-pull-request-runs-what-it-can-break-and-the-queue-every-test.md)).
//! The rules read only paths and file text, so a change always selects the same.

use std::collections::BTreeSet;
use std::path::Path;

use super::affected::dependents;
use super::graph::{Graph, Member};
use impact::Impact;

mod impact;
mod names;
mod reach;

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
    /// Folders whose doc tests run.
    pub(super) docs: BTreeSet<String>,
}

impl Tests {
    fn add(&mut self, package: &str, target: String, filter: &str) {
        self.packages.insert(package.to_owned());
        self.targets.insert(target);
        self.filters
            .insert(format!("(package({package}) & {filter})"));
    }

    /// Every test of a crate.
    fn add_suite(&mut self, package: &str, member: &Member) {
        for target in ["--lib", "--bins", "--tests"] {
            if target != "--lib" || member.lib {
                self.add(package, target.to_owned(), "all()");
            }
        }
        if member.lib {
            self.docs.insert(format!("{}src/", member.dir));
        }
    }
}

/// The tests that `changed` can break, paths relative to the root. `None` is
/// every test.
pub(super) fn select(changed: &[&str], graph: &Graph, files: &dyn Files) -> Option<Tests> {
    let mut impact = Impact::new(graph, files);
    for path in changed {
        impact.path(path);
    }
    if impact.everything {
        return None;
    }
    let mut tests = impact.tests;
    for name in dependents(impact.built, graph) {
        let Some(member) = graph.get(&name) else {
            continue;
        };
        tests.add_suite(&name, member);
    }
    Some(tests)
}

/// The module path of a source file.
fn module(inner: &str) -> String {
    let path = inner.strip_suffix(".rs").unwrap_or(inner);
    let path = path.strip_suffix("/mod").unwrap_or(path);
    let root = matches!(path, "lib" | "main");
    if root {
        String::new()
    } else {
        path.replace('/', "::")
    }
}

pub(super) fn is_markdown(path: &str) -> bool {
    Path::new(path).extension().is_some_and(|e| e == "md")
}

#[cfg(test)]
mod tests;
