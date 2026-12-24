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
    let graph = Graph::from([member("core", true), member("server", false)]);
    let files = Checkout(BTreeMap::from([
        ("crates/core/src/a/b.rs", "/// ```\n/// ```\nfn b() {}"),
        ("crates/core/tests/it/main.rs", "mod chat; mod common;"),
        (
            "crates/core/tests/it/chat.rs",
            "#[test] fn t() { common::join(\"echo\") }",
        ),
        ("crates/core/tests/it/world.rs", "#[test] fn t() {}"),
        ("crates/core/tests/it/common.rs", "pub fn join() {}"),
    ]));
    select(changed, &graph, &files)
}

fn filters(changed: &[&str]) -> Vec<String> {
    run(changed).filters.into_iter().collect()
}

#[test]
fn a_source_file_selects_only_its_module() {
    let tests = run(&["crates/core/src/a/b.rs"]);
    assert_eq!(
        filters(&["crates/core/src/a/b.rs"]),
        [r"(package(core) & kind(lib) & test(/^a::b::(\w*tests\w*::|[^:]+$)/))"]
    );
    assert_eq!(tests.targets, BTreeSet::from(["--lib".to_owned()]));
    assert_eq!(tests.docs.len(), 1);
}

#[test]
fn a_root_file_does_not_select_the_whole_crate() {
    assert_eq!(
        filters(&["crates/core/src/lib.rs"]),
        [r"(package(core) & kind(lib) & test(/^(\w*tests\w*::|[^:]+$)/))"]
    );
}

#[test]
fn a_test_file_selects_its_module() {
    assert_eq!(
        filters(&["crates/core/tests/it/world.rs"]),
        ["(package(core) & binary(it) & test(/^world::/))"]
    );
}

#[test]
fn a_helper_and_a_plugin_select_the_modules_that_use_them() {
    let chat = ["(package(core) & binary(it) & test(/^chat::/))"];
    assert_eq!(filters(&["crates/core/tests/it/common.rs"]), chat);
    assert_eq!(filters(&["test/plugins/echo/src/lib.rs"]), chat);
}

#[test]
fn a_crate_without_a_library_tests_its_binary() {
    let tests = run(&["crates/server/src/main.rs"]);
    assert_eq!(tests.targets, BTreeSet::from(["--bin=server".to_owned()]));
}

#[test]
fn manifests_lock_files_and_documents_select_no_test() {
    let changed = [
        "Cargo.lock",
        "Cargo.toml",
        "crates/core/Cargo.toml",
        "README.md",
    ];
    assert_eq!(run(&changed), Tests::default());
}
