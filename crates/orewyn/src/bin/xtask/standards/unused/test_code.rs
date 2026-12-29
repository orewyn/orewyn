//! Which lines of the sources are no test.

use std::collections::BTreeSet;

use super::super::sources::Source;

/// A file that is no test, and its lines of code outside `#[cfg(test)]`, with
/// their numbers.
pub(in crate::standards) struct Shipped<'a> {
    pub(super) source: &'a Source,
    pub(super) lines: Vec<(usize, &'a str)>,
}

/// The sources without their tests: the files of `test/`, `tests/` and
/// `benches/`, those named `tests.rs`, and whatever stands under `#[cfg(test)]`.
pub(in crate::standards) fn outside(sources: &[Source]) -> Vec<Shipped<'_>> {
    let mut test_modules = BTreeSet::new();
    let mut shipped: Vec<_> = sources
        .iter()
        .filter(|source| !in_test_folder(&source.path))
        .map(|source| Shipped {
            source,
            lines: without_test_items(source, &mut test_modules),
        })
        .collect();
    shipped.retain(|file| {
        let path = file.source.path.as_str();
        !test_modules.iter().any(|module| holds(module, path))
    });
    shipped
}

fn in_test_folder(path: &str) -> bool {
    path.starts_with("test/")
        || path.contains("/tests/")
        || path.contains("/benches/")
        || path.ends_with("/tests.rs")
}

/// Whether the module at `module`, a path without `.rs`, holds the file `path`.
fn holds(module: &str, path: &str) -> bool {
    path.strip_prefix(module)
        .is_some_and(|rest| rest == ".rs" || rest.starts_with('/'))
}

/// The lines of `source` that no test holds. Adds the files that it declares
/// under `#[cfg(test)]` to `test_modules`.
fn without_test_items<'a>(
    source: &'a Source,
    test_modules: &mut BTreeSet<String>,
) -> Vec<(usize, &'a str)> {
    let mut lines = (1..)
        .zip(source.text.lines())
        .filter(|(_, line)| !line.trim_start().starts_with("//"));
    let mut kept = Vec::new();
    while let Some((number, line)) = lines.next() {
        if line.trim() == "#[cfg(test)]" {
            let item = skip_item(&mut lines);
            test_modules.extend(item.and_then(|(path, first)| module(&source.path, path, first)));
        } else {
            kept.push((number, line));
        }
    }
    kept
}

/// Takes the lines of the item that `lines` starts with, and returns its first
/// line and what its `#[path]` names. rustfmt puts the brace that closes it
/// under its first line.
fn skip_item<'a>(
    lines: &mut impl Iterator<Item = (usize, &'a str)>,
) -> Option<(Option<&'a str>, &'a str)> {
    let mut path = None;
    let first = lines.map(|(_, line)| line).find(|line| {
        let attribute = line.trim_start().strip_prefix("#[");
        path = path.or_else(|| attribute?.strip_prefix("path = \"")?.strip_suffix("\"]"));
        attribute.is_none()
    })?;
    if !first.ends_with([';', ',', '}']) {
        let indent = &first[..first.len() - first.trim_start().len()];
        lines.find(|(_, line)| {
            line.strip_prefix(indent)
                .is_some_and(|rest| rest.starts_with('}'))
        });
    }
    Some((path, first))
}

/// The module that `line` declares in the file `from`, as a path without `.rs`.
fn module(from: &str, path: Option<&str>, line: &str) -> Option<String> {
    let name = line.strip_suffix(';')?.split_once("mod ")?.1;
    let (folder, file) = from.rsplit_once('/')?;
    if let Some(path) = path {
        return Some(format!("{folder}/{}", path.strip_suffix(".rs")?));
    }
    Some(match file {
        "lib.rs" | "main.rs" | "mod.rs" => format!("{folder}/{name}"),
        _ => format!("{}/{name}", from.strip_suffix(".rs")?),
    })
}

#[cfg(test)]
pub(super) mod tests;
