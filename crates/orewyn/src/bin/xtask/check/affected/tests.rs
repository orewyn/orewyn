use super::super::graph::Member;
use super::*;

/// `core` ← `edge` ← `server`; `bench` uses `core` in its tests only.
fn graph() -> Graph {
    let member = |name: &str, deps: &[&str], dev: &[&str], reads: &[&'static str], lib| {
        let member = Member {
            dir: format!("crates/{name}/"),
            deps: deps.iter().map(|&d| d.to_owned()).collect(),
            dev_deps: dev.iter().map(|&d| d.to_owned()).collect(),
            reads: reads.iter().copied().collect(),
            lib,
        };
        (name.to_owned(), member)
    };
    Graph::from([
        member("core", &[], &[], &["wit"], true),
        member("edge", &["core"], &[], &[], true),
        member("server", &["edge"], &[], &["test/plugins"], false),
        member("bench", &[], &["core"], &[], true),
    ])
}

fn crates(changed: &[&str]) -> Vec<String> {
    let selection = select(changed, &graph());
    selection.crates.unwrap_or_default().into_iter().collect()
}

#[test]
fn documents_select_no_crate() {
    let selection = select(&["README.md", "docs/adr/0001-a.md"], &graph());
    assert!(!selection.tests_anything());
}

#[test]
fn a_crate_selects_its_dependents() {
    assert_eq!(crates(&["crates/edge/src/lib.rs"]), ["edge", "server"]);
    assert_eq!(
        crates(&["crates/core/src/lib.rs"]),
        ["bench", "core", "edge", "server"]
    );
}

#[test]
fn a_file_read_by_tests_selects_only_its_readers() {
    let selection = select(&["test/plugins/a/src/lib.rs"], &graph());
    assert_eq!(crates(&["test/plugins/a/src/lib.rs"]), ["server"]);
    assert_eq!(
        selection.steps,
        BTreeSet::from([Step::Plugins, Step::Templates])
    );
}

#[test]
fn a_compiled_input_selects_the_dependents_of_its_readers() {
    assert_eq!(
        crates(&["wit/orewyn/a.wit"]),
        ["bench", "core", "edge", "server"]
    );
}

#[test]
fn an_unknown_path_selects_every_crate() {
    let selection = select(&["Cargo.lock"], &graph());
    assert_eq!(crates(&["Cargo.lock"]).len(), 4);
    assert!(selection.steps.contains(&Step::Templates));
    assert!(selection.steps.contains(&Step::SkillExamples));
}

#[test]
fn a_crate_without_a_library_has_no_doc_tests() {
    let selection = select(&["crates/server/src/main.rs"], &graph());
    assert!(selection.packages().is_some() && selection.doc_packages().is_none());
}
