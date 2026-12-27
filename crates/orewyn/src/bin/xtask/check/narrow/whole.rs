//! Whole test suites, for every crate but the one that is still too large.

use super::super::graph::{Graph, INPUT_DIRS, Member};
use super::{LARGE, Tests, add};

/// Crates whose behaviour the suite of another crate tests.
const TESTED_BY: [(&str, &str); 1] = [("orewyn-macros", "orewyn-sdk")];

/// Every test of a crate, and of the crate that tests it.
pub(super) fn suite(tests: &mut Tests, graph: &Graph, name: &str, member: &Member) {
    let by = TESTED_BY.iter().filter(|(tested, _)| *tested == name);
    let by = by.filter_map(|(_, tester)| graph.get_key_value(*tester));
    let by = by.map(|(name, member)| (name.as_str(), member));
    for (name, member) in by.chain([(name, member)]) {
        for target in ["--lib", "--bins", "--tests"] {
            if target != "--lib" || member.lib {
                add(tests, name, target.to_owned(), "all()");
            }
        }
        if member.lib {
            tests.docs.insert(format!("{}src/", member.dir));
        }
    }
}

/// The crates that read a changed input, such as `wit/`, run their suites.
pub(super) fn readers(tests: &mut Tests, graph: &Graph, path: &str) {
    // Of the documents only the guides are compiled into tests.
    if path.starts_with("docs/") && !path.starts_with("docs/guides/") {
        return;
    }
    let read = |dir: &&str| path.strip_prefix(*dir).is_some_and(|r| r.starts_with('/'));
    let Some(dir) = INPUT_DIRS.iter().find(|dir| read(dir)) else {
        return;
    };
    for (name, member) in graph {
        if name != LARGE && member.reads.contains(dir) {
            suite(tests, graph, name, member);
        }
    }
}
