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

struct Empty;

impl Files for Empty {
    fn text(&self, _: &str) -> String {
        String::new()
    }

    fn under(&self, _: &str) -> Vec<String> {
        Vec::new()
    }

    fn exists(&self, _: &str) -> bool {
        false
    }
}

fn selected(changed: &[&str]) -> Selection {
    select(changed, &graph(), &Empty)
}

fn crates(changed: &[&str]) -> Vec<String> {
    let selection = selected(changed);
    selection.crates.unwrap_or_default().into_iter().collect()
}

#[test]
fn documents_select_no_crate() {
    let selection = selected(&["README.md", "docs/adr/ADR-0001-a.md"]);
    assert!(!selection.tests_anything());
}

#[test]
fn a_crate_lints_and_tests_its_dependents() {
    assert_eq!(crates(&["crates/edge/src/lib.rs"]), ["edge", "server"]);
    let tests = selected(&["crates/core/src/a.rs"])
        .tests
        .unwrap_or_default();
    let all = ["bench", "core", "edge", "server"].map(str::to_owned);
    assert_eq!(tests.packages, BTreeSet::from(all));
    let sdk = selected(&["crates/orewyn-sdk/src/lib.rs"]);
    let steps = BTreeSet::from([Step::Templates, Step::SkillExamples]);
    assert!(sdk.steps.is_superset(&steps));
}

#[test]
fn a_file_read_by_tests_lints_only_its_readers() {
    let changed = ["test/plugins/a/src/lib.rs"];
    assert_eq!(crates(&changed), ["server"]);
    assert_eq!(selected(&changed).steps, BTreeSet::from([Step::Plugins]));
}

#[test]
fn a_compiled_input_lints_the_dependents_of_its_readers() {
    assert_eq!(
        crates(&["wit/orewyn/a.wit"]),
        ["bench", "core", "edge", "server"]
    );
}

#[test]
fn an_unknown_path_lints_and_tests_every_crate() {
    let selection = selected(&["Cargo.lock"]);
    assert_eq!(crates(&["Cargo.lock"]).len(), 4);
    assert!(selection.tests.is_none());
}

#[test]
fn a_skill_text_runs_no_example_and_an_example_does() {
    assert!(selected(&["skills/a/SKILL.md"]).steps.is_empty());
    let example = selected(&["skills/a/examples/b/src/lib.rs"]);
    assert_eq!(example.steps, BTreeSet::from([Step::SkillExamples]));
}

#[test]
fn a_slow_static_check_runs_only_after_a_change_to_its_paths() {
    let selection = selected(&["crates/core/src/a.rs"]);
    assert!(!selection.touches(&["wit/", "schema/"]));
    assert!(selected(&["wit/orewyn/a.wit"]).touches(&["wit/"]));
    assert!(Selection::full().touches(&["wit/"]));
}

#[test]
fn a_change_that_can_break_a_fuzz_target_builds_them_all() {
    let builds = |path| super::super::builds_fuzz_targets(&selected(&[path]));
    for path in [
        "crates/orewyn/src/lib.rs",
        "test/fuzz/fuzz_targets/a.rs",
        "Cargo.lock",
    ] {
        assert!(builds(path), "{path}");
    }
    assert!(!builds("docs/guides/a.md"));
    assert!(super::super::builds_fuzz_targets(&Selection::full()));
}
