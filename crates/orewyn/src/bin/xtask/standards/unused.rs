//! Nothing stands in the code that nothing uses
//! ([ADR-0539](../../../../../../docs/adr/ADR-0539-refuse-copied-and-unused-code.md)).
//!
//! The compiler warns of an unused private item, but a `pub` one of a library
//! may have users that it does not see. Here every user is in the repository,
//! apart from those of a crate with `public-api = true` in
//! `[package.metadata.standards]`. An item is used when its name stands
//! anywhere else in the Rust files, so the check misses some and never reports
//! one that is used.

use std::collections::BTreeMap;

use toml::{Table, Value};

use super::deps;
use super::sources::Source;

const KINDS: [&str; 7] = ["const", "enum", "fn", "static", "struct", "trait", "type"];

/// How often each word stands in the code.
pub(super) type Words<'a> = BTreeMap<&'a str, usize>;

/// Counts the words of `sources`, apart from comments.
pub(super) fn words<'a>(sources: impl IntoIterator<Item = &'a Source>) -> Words<'a> {
    let mut words = Words::new();
    for word in sources
        .into_iter()
        .flat_map(|s| code(&s.text))
        .flat_map(|(_, l)| split(l))
    {
        *words.entry(word).or_default() += 1;
    }
    words
}

/// Reports each `pub` item of the member in `dir` whose name `words` holds once.
pub(super) fn items(
    sources: &[Source],
    dir: &str,
    manifest: &Table,
    words: &Words<'_>,
    problems: &mut Vec<String>,
) {
    if setting(manifest, "public-api").and_then(Value::as_bool) == Some(true) {
        return;
    }
    let src = format!("{dir}src/");
    for source in sources
        .iter()
        .filter(|s| s.path.starts_with(&src) && s.is_hand_written() && !s.is_test())
    {
        for (number, line) in code(&source.text) {
            let Some(name) = public_item(line) else {
                continue;
            };
            if words.get(name) == Some(&1) {
                problems.push(format!(
                    "{}:{number}: nothing uses `{name}`: remove it",
                    source.path
                ));
            }
        }
    }
}

/// Reports each dependency of the member in `dir` that its code never names.
/// `unnamed-dependencies` in `[package.metadata.standards]` lists the ones it
/// needs all the same, each with the reason.
pub(super) fn dependencies(
    sources: &[Source],
    member: &str,
    dir: &str,
    manifest: &Table,
    problems: &mut Vec<String>,
) {
    let words = words(sources.iter().filter(|s| s.path.starts_with(dir)));
    let unnamed = setting(manifest, "unnamed-dependencies").and_then(Value::as_table);
    for (name, _) in deps::all(manifest) {
        let excused = unnamed.is_some_and(|u| u.contains_key(name));
        if name != member && !excused && !library_names(name).any(|n| words.contains_key(&*n)) {
            problems.push(format!(
                "{member}: nothing uses the dependency {name}: remove it"
            ));
        }
    }
}

/// The names that the library of the package `name` may have in code: that of
/// `md-5` is `md5`, and that of `rustls-webpki` is `webpki`.
fn library_names(name: &str) -> impl Iterator<Item = String> {
    let last = name.split_once('-').map_or(name, |(_, rest)| rest);
    [
        name.replace('-', "_"),
        name.replace('-', ""),
        last.replace('-', "_"),
    ]
    .into_iter()
}

fn setting<'a>(manifest: &'a Table, key: &str) -> Option<&'a Value> {
    let package = manifest.get("package")?;
    package.get("metadata")?.get("standards")?.get(key)
}

/// The lines of `text` that are no comment, with their numbers.
fn code(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| !line.trim_start().starts_with("//"))
        .map(|(index, line)| (index + 1, line))
}

fn split(line: &str) -> impl Iterator<Item = &str> {
    line.split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|word| !word.is_empty())
}

/// The name of the `pub` item that `line` starts, if it starts one.
fn public_item(line: &str) -> Option<&str> {
    let line = line.trim_start().strip_prefix("pub")?;
    let mut words = split(line).skip_while(|w| !KINDS.contains(w));
    let kind = words.next()?;
    // `pub const fn name`.
    let name = words.next().filter(|_| line.starts_with([' ', '(']))?;
    if kind == "const" && matches!(name, "fn" | "async") {
        words.find(|w| *w != "fn")
    } else {
        Some(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(path: &str, text: &str) -> Source {
        Source {
            path: path.to_owned(),
            text: text.to_owned(),
        }
    }

    fn unused_items(sources: &[Source], manifest: &str) -> Vec<String> {
        let mut problems = Vec::new();
        let manifest = toml::from_str(manifest).unwrap();
        items(sources, "a/", &manifest, &words(sources), &mut problems);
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
}
