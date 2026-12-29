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
use surface::Marks;

mod surface;
mod test_code;

pub(super) use test_code::{Shipped, outside};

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

/// Counts the words of the lines that stand outside tests.
pub(super) fn words_outside_tests<'a>(shipped: &[Shipped<'a>]) -> Words<'a> {
    let mut words = Words::new();
    for word in shipped
        .iter()
        .flat_map(|file| &file.lines)
        .flat_map(|(_, line)| split(line))
    {
        *words.entry(word).or_default() += 1;
    }
    words
}

/// Reports each `pub` item of the member in `dir` whose name `words` holds
/// once, or `outside_tests` holds once and no mark says that it is for tests.
pub(super) fn items(
    shipped: &[Shipped<'_>],
    dir: &str,
    manifest: &Table,
    words: &Words<'_>,
    outside_tests: &Words<'_>,
    problems: &mut Vec<String>,
) {
    if setting(manifest, "public-api").and_then(Value::as_bool) == Some(true) {
        return;
    }
    let test_crate = setting(manifest, "test-surface").is_some();
    let src = format!("{dir}src/");
    for file in shipped
        .iter()
        .filter(|f| f.source.path.starts_with(&src) && f.source.is_hand_written())
    {
        let path = &file.source.path;
        let mut marks = Marks::of(file.source);
        for (number, line) in &file.lines {
            let Some(name) = public_item(line) else {
                continue;
            };
            let why = if words.get(name) == Some(&1) {
                "nothing uses"
            } else if outside_tests.get(name) != Some(&1) || marks.excuses(*number) || test_crate {
                continue;
            } else {
                "only tests name"
            };
            problems.push(format!("{path}:{number}: {why} `{name}`: remove it"));
        }
        problems.extend(marks.idle().map(|number| {
            format!("{path}:{number}: no item here is for tests alone: remove the mark")
        }));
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
mod tests;
