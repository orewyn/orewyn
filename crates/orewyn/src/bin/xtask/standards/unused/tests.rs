use super::*;
use crate::standards::sources::source;

fn unused_items(sources: &[Source], manifest: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let manifest = toml::from_str(manifest).unwrap();
    let (all, shipped) = (words(sources), outside(sources));
    let outside_tests = words_outside_tests(&shipped);
    items(
        &shipped,
        "a/",
        &manifest,
        &all,
        &outside_tests,
        &mut problems,
    );
    problems
}

#[test]
fn an_item_is_named_after_its_kind() {
    assert_eq!(public_item("    pub fn a(b: C) -> D {"), Some("a"));
    assert_eq!(public_item("pub(crate) const fn a() {}"), Some("a"));
    assert_eq!(public_item("pub(in crate::x) struct A;"), Some("A"));
    assert_eq!(public_item("pub const A: u8 = 1;"), Some("A"));
    assert_eq!(public_item("fn a() {}"), None);
    assert_eq!(public_item("pub mod a;"), None);
    assert_eq!(public_item("public fn"), None);
}

#[test]
fn a_public_item_that_nothing_names_is_a_problem() {
    let lib = source(
        "a/src/lib.rs",
        "pub fn used() {}\n// lonely()\npub fn lonely() {}\n",
    );
    let user = source("b/src/lib.rs", "a::used();");
    assert_eq!(
        unused_items(&[lib, user], ""),
        ["a/src/lib.rs:3: nothing uses `lonely`: remove it"]
    );
}

#[test]
fn a_public_crate_has_users_elsewhere() {
    let lib = source("a/src/lib.rs", "pub fn lonely() {}");
    let public = "[package.metadata.standards]\npublic-api = true";
    assert!(unused_items(&[lib], public).is_empty());
}

#[test]
fn a_dependency_that_the_code_never_names_is_a_problem() {
    let lib = source(
        "a/src/lib.rs",
        "use serde_json::Value;\nuse md5::Md5;\nwebpki::x();",
    );
    let manifest = "[package.metadata.standards.unnamed-dependencies]\nmacros = \"why\"\n\
         [dependencies]\nserde_json = \"1\"\nmd-5 = \"1\"\nrustls-webpki = \"1\"\n\
         macros = \"1\"\nleft-over = \"1\"\n[dev-dependencies]\na = \"1\"";
    let mut problems = Vec::new();
    let manifest = toml::from_str(manifest).unwrap();
    dependencies(&[lib], "a", "a/", &manifest, &mut problems);
    assert_eq!(
        problems,
        ["a: nothing uses the dependency left-over: remove it"]
    );
}

#[test]
fn an_item_for_tests_alone_needs_a_mark() {
    let lib = source(
        "a/src/lib.rs",
        "pub fn plain() {}\n// test surface: why\npub fn marked() {}\n\
         // test surface: why\npub fn shipped() {}\nfn a() { shipped(); }\n",
    );
    let test = source("a/tests/it/main.rs", "plain(); marked(); shipped();");
    assert_eq!(
        unused_items(&[lib, test], ""),
        [
            "a/src/lib.rs:1: only tests name `plain`: remove it",
            "a/src/lib.rs:4: no item here is for tests alone: remove the mark",
        ]
    );
}

#[test]
fn a_file_and_a_crate_may_be_for_tests() {
    let test = source("a/tests/it/main.rs", "plain();");
    let marked = source("a/src/lib.rs", "//! test surface: why\npub fn plain() {}");
    assert!(unused_items(&[marked, test], "").is_empty());
    let lib = source("a/src/lib.rs", "pub fn plain() {}");
    let test = source("a/tests/it/main.rs", "plain();");
    let manifest = "[package.metadata.standards]\ntest-surface = \"why\"";
    assert!(unused_items(&[lib, test], manifest).is_empty());
}
