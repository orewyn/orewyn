//! The tests of a changed helper: a file under `tests/` without a test of its own.

use super::{Files, Tests, binary, module};

/// Selects the tests of `target` that use the helper `inner`, a path in `root`.
pub(super) fn users(
    tests: &mut Tests,
    package: &str,
    target: &str,
    (root, inner): (&str, &str),
    files: &dyn Files,
) {
    let path = format!("{root}{inner}");
    // Code that used a deleted or moved helper changed to compile, and that
    // change selects its tests. So does a new module that a parent declares.
    if !files.exists(&path) || declares_only(&files.text(&path)) {
        return;
    }
    let helper = module(inner);
    let (parent, stem) = helper.rsplit_once("::").unwrap_or(("", &helper));
    // A helper in the folder of a test module is that module's.
    let owner = owner(root, parent, files);
    if let Some(owner) = owner {
        binary(tests, package, target, owner);
    }
    let parent = parent.rsplit("::").next().unwrap_or_default();
    for user in files.under(root) {
        let text = files.text(&user);
        if user != path && text.contains("test]") && names(&text, parent, stem) {
            binary(tests, package, target, &module(&user[root.len()..]));
        }
    }
}

/// Whether the file only declares modules.
fn declares_only(text: &str) -> bool {
    let declares = ["//", "#!", "#[", "mod ", "pub mod ", "pub(crate) mod "];
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    lines.all(|line| declares.iter().any(|start| line.starts_with(start)))
}

/// The nearest module around a helper that has tests of its own.
fn owner<'a>(root: &str, mut parent: &'a str, files: &dyn Files) -> Option<&'a str> {
    while !parent.is_empty() {
        let folder = format!("{root}{}", parent.replace("::", "/"));
        let has_tests = |path: String| files.text(&path).contains("test]");
        if has_tests(format!("{folder}.rs")) || has_tests(format!("{folder}/mod.rs")) {
            return Some(parent);
        }
        parent = parent.rsplit_once("::").map_or("", |p| p.0);
    }
    None
}

/// Whether `text` names the module `stem` of `parent`: `parent::stem`, also in a
/// group such as `parent::{other, stem}`. A module at the top has no parent.
fn names(text: &str, parent: &str, stem: &str) -> bool {
    if parent.is_empty() {
        return text.contains(&format!("{stem}::"));
    }
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let path = format!("{parent}::");
    text.match_indices(&path).any(|(at, _)| {
        let rest = &text[at + path.len()..];
        match rest.strip_prefix('{') {
            Some(group) => group_of(group).split(|c| !word(c)).any(|w| w == stem),
            None => rest.split(|c| !word(c)).next() == Some(stem),
        }
    })
}

/// The text of a group of `use`, up to the brace that closes it.
fn group_of(text: &str) -> &str {
    let mut open = 1_u32;
    let end = text.find(|c| {
        open += u32::from(c == '{');
        open -= u32::from(c == '}');
        open == 0
    });
    &text[..end.unwrap_or(text.len())]
}
