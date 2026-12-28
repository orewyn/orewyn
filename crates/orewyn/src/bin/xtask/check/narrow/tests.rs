use std::collections::BTreeMap;

use super::*;

struct Checkout(BTreeMap<&'static str, &'static str>);

impl Files for Checkout {
    fn text(&self, path: &str) -> String {
        self.0.get(path).map_or_else(String::new, |&t| t.to_owned())
    }

    fn under(&self, dir: &str) -> Vec<String> {
        let paths = self.0.keys().filter(|p| p.starts_with(dir));
        let paths = paths.filter(|p| Path::new(p).extension().is_some_and(|e| e == "rs"));
        paths.map(|&p| p.to_owned()).collect()
    }

    fn exists(&self, path: &str) -> bool {
        self.0.contains_key(path)
    }
}

/// `core` ← `engine`, whose tests load plugins; `tool` stands alone.
fn run(changed: &[&str]) -> Option<Tests> {
    let member = |name: &str, deps: &[&str], reads: &[&'static str]| {
        let member = Member {
            dir: format!("crates/{name}/"),
            deps: deps.iter().map(|&d| d.to_owned()).collect(),
            reads: reads.iter().copied().collect(),
            lib: true,
            ..Member::default()
        };
        (name.to_owned(), member)
    };
    let graph = Graph::from([
        member("core", &[], &[]),
        member("engine", &["core"], &["test/plugins"]),
        member("tool", &[], &[]),
    ]);
    let it = [
        ("main.rs", "mod chat; mod common; mod world;"),
        (
            "chat.rs",
            "use crate::common; #[test] fn t() { common::join::ann() }",
        ),
        (
            "world.rs",
            "use crate::common::{self as kit}; fn t() { kit::flat(\"test_echo\") }",
        ),
        (
            "lonely.rs",
            "// See crate::common::join.\n#[test] fn t() { engine::common::join() }",
        ),
        (
            "common/mod.rs",
            "pub mod join; pub mod clock; pub mod more; pub struct World; fn flat() {}",
        ),
        ("common/join.rs", "use super::clock::{Clock, tick as beat};"),
        ("common/clock.rs", "pub struct Clock;"),
        (
            "common/more.rs",
            "use super::World; impl World { fn more() {} }",
        ),
        ("common/say.rs", "macro_rules! say { () => {} }"),
        (
            "glob.rs",
            "use super::chat::*; fn t() { common::join::ann() }",
        ),
        ("starts.rs", "fn t() { env!(\"CARGO_BIN_EXE_play\") }"),
        ("data.rs", "fn t() { include_str!(\"../cases/a.json\") }"),
        (
            "flows.rs",
            "fn t() { read(\"../../.github/workflows/check.yml\") }",
        ),
    ];
    let it = it.map(|(path, text)| (&*format!("crates/engine/tests/it/{path}").leak(), text));
    let files = Checkout(
        it.into_iter()
            .chain([
                (
                    "test/plugins/echo/Cargo.toml",
                    "[package]\nname = \"test-echo\"",
                ),
                (
                    "test/plugins/quiet/Cargo.toml",
                    "[package]\nname = \"test-quiet\"",
                ),
            ])
            .collect(),
    );
    select(changed, &graph, &files)
}

/// The test modules of `engine` that a change selects, or `*` for all of a crate.
fn picked(changed: &str) -> Vec<String> {
    let tests = run(&[changed]).expect("not every test");
    let names = tests.filters.iter().map(|filter| {
        let module = filter
            .split("/^")
            .nth(1)
            .and_then(|f| f.split("::/").next());
        module.map_or_else(|| filter.clone(), str::to_owned)
    });
    names.collect()
}

const IT: &str = "crates/engine/tests/it/";

#[test]
fn a_changed_crate_runs_its_dependents_whole() {
    let whole = |name| format!("(package({name}) & all())");
    assert_eq!(
        picked("crates/core/src/a.rs"),
        ["core", "engine"].map(whole)
    );
    assert_eq!(picked("crates/engine/Cargo.toml"), [whole("engine")]);
    assert_eq!(picked("crates/tool/src/lib.rs"), [whole("tool")]);
}

#[test]
fn a_path_that_no_rule_knows_runs_every_test() {
    for path in [
        "Cargo.lock",
        "Cargo.toml",
        ".config/nextest.toml",
        "vendor/a/b.rs",
    ] {
        assert_eq!(run(&[path]), None, "{path}");
    }
}

#[test]
fn documents_run_no_test() {
    let documents = [
        "README.md",
        "docs/adr/ADR-0001-a.md",
        "crates/core/README.md",
    ];
    assert_eq!(run(&documents), Some(Tests::default()));
}

#[test]
fn a_test_without_users_runs_alone() {
    assert_eq!(picked(&format!("{IT}lonely.rs")), ["lonely"]);
}

/// `chat` uses `join`, which uses `clock`. `glob` takes `common` from `chat`.
#[test]
fn a_helper_runs_all_that_reach_it_over_other_helpers() {
    assert_eq!(
        picked(&format!("{IT}common/clock.rs")),
        ["chat", "common::clock", "common::join", "glob"]
    );
}

#[test]
fn a_type_with_more_methods_elsewhere_runs_who_uses_the_type() {
    let picked = picked(&format!("{IT}common/more.rs"));
    assert!(picked.contains(&"world".to_owned()), "{picked:?}");
    assert!(!picked.contains(&"lonely".to_owned()), "{picked:?}");
}

#[test]
fn a_macro_or_the_main_file_runs_the_whole_binary() {
    for file in ["common/say.rs", "main.rs", "common/cases.json"] {
        assert_eq!(
            picked(&format!("{IT}{file}")),
            ["(package(engine) & binary(it))"]
        );
    }
}

#[test]
fn an_input_runs_the_modules_that_read_it() {
    assert_eq!(picked("crates/engine/tests/cases/a.json"), ["data"]);
    assert_eq!(picked(".github/workflows/check.yml"), ["flows"]);
    assert_eq!(picked("test/plugins/echo/src/lib.rs"), ["world"]);
    assert_eq!(
        picked("crates/engine/src/bin/play/main.rs"),
        ["starts", "(package(engine) & binary(play))"]
    );
}

#[test]
fn a_plugin_that_no_test_names_runs_all_that_load_plugins() {
    assert_eq!(
        picked("test/plugins/quiet/src/lib.rs"),
        ["(package(engine) & all())"]
    );
    assert_eq!(
        picked("test/plugins/Cargo.lock"),
        ["(package(engine) & all())"]
    );
}

#[test]
fn a_file_of_unit_tests_runs_only_its_crate() {
    assert_eq!(
        picked("crates/core/src/a/tests.rs"),
        ["(package(core) & kind(lib))"]
    );
}
