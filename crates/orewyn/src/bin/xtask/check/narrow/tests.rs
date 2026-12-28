use std::collections::BTreeMap;

use super::super::graph::Member;
use super::*;

struct Checkout(BTreeMap<&'static str, &'static str>);

impl Files for Checkout {
    fn text(&self, path: &str) -> String {
        self.0.get(path).map_or_else(String::new, |&t| t.to_owned())
    }

    fn under(&self, dir: &str) -> Vec<String> {
        let paths = self.0.keys().filter(|p| p.starts_with(dir));
        paths.map(|&p| p.to_owned()).collect()
    }

    fn exists(&self, path: &str) -> bool {
        self.0.contains_key(path)
    }
}

fn run(changed: &[&str]) -> Tests {
    let member = |name: &str, lib| {
        let member = Member {
            dir: format!("crates/{name}/"),
            lib,
            ..Member::default()
        };
        (name.to_owned(), member)
    };
    let graph = Graph::from([
        member("orewyn", true),
        member("server", false),
        member("orewyn-sdk", true),
        member("orewyn-macros", false),
    ]);
    let files = Checkout(BTreeMap::from([
        ("crates/orewyn/src/a/b.rs", "/// ```\n/// ```\nfn b() {}"),
        ("crates/orewyn/tests/it/main.rs", "mod chat; mod common;"),
        (
            "crates/orewyn/tests/it/chat.rs",
            "#[test] fn t() { common::join(\"echo\") }",
        ),
        ("crates/orewyn/tests/it/world.rs", "#[test] fn t() {}"),
        ("crates/orewyn/tests/it/common.rs", "pub fn join() {}"),
        (
            "crates/orewyn/tests/it/cases/mod.rs",
            "mod play; #[test] fn t() {}",
        ),
        ("crates/orewyn/tests/it/cases/play.rs", "pub fn play() {}"),
        ("crates/orewyn/tests/it/kit/blocks.rs", "pub fn place() {}"),
        (
            "crates/orewyn/tests/it/hives.rs",
            "#[test] fn t() { kit::{a::{b}, blocks} }",
        ),
        (
            "crates/orewyn/tests/it/piston.rs",
            "#[test] fn t() { vanilla::blocks::x() }",
        ),
        ("crates/orewyn/tests/it/topics.rs", "//! Topics.\nmod one;"),
        (
            "crates/orewyn/tests/it/sky.rs",
            "#[test] fn t() { topics::one() }",
        ),
    ]));
    select(changed, &graph, &files)
}

fn filters(changed: &[&str]) -> Vec<String> {
    run(changed).filters.into_iter().collect()
}

#[test]
fn a_source_file_selects_only_its_module() {
    let tests = run(&["crates/orewyn/src/a/b.rs"]);
    assert_eq!(
        filters(&["crates/orewyn/src/a/b.rs"]),
        [r"(package(orewyn) & kind(lib) & test(/^a::b::(\w*tests\w*::|[^:]+$)/))"]
    );
    assert_eq!(tests.targets, BTreeSet::from(["--lib".to_owned()]));
    assert_eq!(tests.docs.len(), 1);
}

#[test]
fn a_root_file_does_not_select_the_whole_crate() {
    assert_eq!(
        filters(&["crates/orewyn/src/lib.rs"]),
        [r"(package(orewyn) & kind(lib) & test(/^(\w*tests\w*::|[^:]+$)/))"]
    );
}

#[test]
fn a_test_file_selects_its_module() {
    assert_eq!(
        filters(&["crates/orewyn/tests/it/world.rs"]),
        ["(package(orewyn) & binary(it) & test(/^world::/))"]
    );
}

#[test]
fn a_helper_and_a_plugin_select_the_modules_that_use_them() {
    let chat = ["(package(orewyn) & binary(it) & test(/^chat::/))"];
    assert_eq!(filters(&["crates/orewyn/tests/it/common.rs"]), chat);
    assert_eq!(filters(&["test/plugins/echo/src/lib.rs"]), chat);
}

#[test]
fn a_helper_selects_only_the_modules_that_name_it_by_its_parent() {
    assert_eq!(
        filters(&["crates/orewyn/tests/it/kit/blocks.rs"]),
        ["(package(orewyn) & binary(it) & test(/^hives::/))"]
    );
}

#[test]
fn a_helper_of_a_test_module_selects_that_module() {
    assert_eq!(
        filters(&["crates/orewyn/tests/it/cases/play.rs"]),
        ["(package(orewyn) & binary(it) & test(/^cases::/))"]
    );
}

#[test]
fn a_file_that_only_declares_modules_selects_no_test() {
    assert!(filters(&["crates/orewyn/tests/it/topics.rs"]).is_empty());
}

#[test]
fn another_crate_runs_its_whole_suite() {
    let tests = run(&["crates/server/Cargo.toml"]);
    let targets = ["--bins", "--tests"].map(str::to_owned);
    assert_eq!(tests.targets, BTreeSet::from(targets));
    assert_eq!(
        filters(&["crates/server/src/main.rs"]),
        ["(package(server) & all())"]
    );
    assert_eq!(run(&["crates/server/README.md"]), Tests::default());
}

#[test]
fn a_helper_that_is_gone_selects_no_module_that_names_its_stem() {
    assert!(filters(&["crates/orewyn/tests/it/moved/common.rs"]).is_empty());
}

#[test]
fn a_change_to_the_macros_runs_the_suite_of_the_sdk_too() {
    assert_eq!(
        filters(&["crates/orewyn-macros/src/lib.rs"]),
        [
            "(package(orewyn-macros) & all())",
            "(package(orewyn-sdk) & all())"
        ]
    );
}

#[test]
fn manifests_lock_files_and_documents_select_no_test() {
    let changed = [
        "Cargo.lock",
        "Cargo.toml",
        "crates/orewyn/Cargo.toml",
        "README.md",
    ];
    assert_eq!(run(&changed), Tests::default());
}
