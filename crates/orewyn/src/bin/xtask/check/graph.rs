//! The workspace crates: what each depends on and which top-level folders its
//! code reads. Both come from the files, so no table has to be kept up to date.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

use crate::{files, workspace};

/// The folders that tests or builds of a crate can read.
pub(super) const INPUT_DIRS: [&str; 7] = [
    "bench",
    "docs",
    "schema",
    "skills",
    "templates",
    PLUGINS,
    "wit",
];

/// The folder of the plugins that tests load.
pub(super) const PLUGINS: &str = "test/plugins";

/// One workspace member.
#[derive(Default)]
pub(super) struct Member {
    /// Its folder, relative to the root, ending in `/`.
    pub(super) dir: String,
    /// Workspace crates in `[dependencies]` and `[build-dependencies]`.
    pub(super) deps: BTreeSet<String>,
    /// Workspace crates in `[dev-dependencies]`.
    pub(super) dev_deps: BTreeSet<String>,
    /// The [`INPUT_DIRS`] its Rust files name.
    pub(super) reads: BTreeSet<&'static str>,
    /// Whether it has a library, and so can have doc tests.
    pub(super) lib: bool,
}

/// The members by package name.
pub(super) type Graph = BTreeMap<String, Member>;

/// Reads the members of the workspace at `root`.
pub(super) fn load(root: &Path) -> Result<Graph> {
    let mut graph = Graph::new();
    for found in workspace::members(root)? {
        let dir = root.join(&found.dir);
        let doc = table(&dir.join("Cargo.toml"))?;
        let mut member = Member {
            dir: found.dir,
            lib: found.lib,
            ..Member::default()
        };
        dependencies(&doc, &mut member);
        scan(&dir, &mut member.reads)?;
        graph.insert(found.name, member);
    }
    // The test plugins are no members, but the tests that load them test what
    // they are built from.
    let built_from = plugin_dependencies(root, &graph)?;
    for member in graph.values_mut() {
        if member.reads.contains(PLUGINS) {
            member.dev_deps.extend(built_from.iter().cloned());
        }
    }
    Ok(graph)
}

/// The members that a test plugin depends on by path.
fn plugin_dependencies(root: &Path, graph: &Graph) -> Result<BTreeSet<String>> {
    let mut found = BTreeSet::new();
    for path in files::walk(&root.join(PLUGINS), &["target"])? {
        if path.file_name().is_some_and(|name| name == "Cargo.toml") {
            let manifest = fs::read_to_string(&path)?;
            let named = graph
                .iter()
                .filter(|(_, m)| manifest.contains(&format!("/{}\"", m.dir.trim_end_matches('/'))));
            found.extend(named.map(|(name, _)| name.clone()));
        }
    }
    Ok(found)
}

fn table(path: &Path) -> Result<toml::Table> {
    let text = fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))
}

/// Collects dependency names, the ones under `[target.*]` too.
fn dependencies(doc: &toml::Table, member: &mut Member) {
    for (key, value) in doc {
        let Some(inner) = value.as_table() else {
            continue;
        };
        match key.as_str() {
            "dependencies" | "build-dependencies" => member.deps.extend(inner.keys().cloned()),
            "dev-dependencies" => member.dev_deps.extend(inner.keys().cloned()),
            _ => dependencies(inner, member),
        }
    }
}

fn scan(dir: &Path, reads: &mut BTreeSet<&'static str>) -> Result<()> {
    for path in files::walk(dir, &["target"])? {
        if path.extension().is_some_and(|e| e == "rs") {
            let code = code(&fs::read_to_string(&path)?);
            reads.extend(INPUT_DIRS.iter().filter(|d| names(&code, d)));
        }
    }
    Ok(())
}

/// `text` without its comment lines, which link to documents and plugins.
pub(super) fn code(text: &str) -> String {
    text.lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Whether `text` names the folder `dir` in a path. Too many matches only run
/// more tests.
fn names(text: &str, dir: &str) -> bool {
    [
        format!("\"{dir}/"),
        format!("/{dir}/"),
        format!("/{dir}\""),
        format!("join(\"{dir}"),
    ]
    .iter()
    .any(|pattern| text.contains(pattern))
}

/// The paths from the folder `dir` on that `text` names, each up to the first
/// character that is not surely part of it, such as the `{` of a pattern.
pub(super) fn literals(text: &str, dir: &str) -> Vec<String> {
    let starts = |at: usize| text[..at].ends_with(['"', '/']);
    text.match_indices(dir)
        .filter(|(at, _)| starts(*at))
        .filter_map(|(at, _)| {
            let end = |c: char| c.is_whitespace() || "\"{}*\\`()[]<>|".contains(c);
            let path = text[at..].split(end).next()?;
            let rest = &path[dir.len()..];
            (rest.is_empty() || rest.starts_with('/')).then(|| path.to_owned())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comment_lines_read_nothing() {
        assert_eq!(code("//! see \"bench/\"\nlet a;"), "let a;");
    }

    #[test]
    fn a_folder_in_a_path_is_found() {
        assert!(names("include_str!(\"../../../wit/a.toml\")", "wit"));
        assert!(names("root.join(\"test/plugins\")", "test/plugins"));
        assert!(!names("the plugins of a world", "test/plugins"));
    }

    #[test]
    fn a_path_counts_up_to_its_first_unknown_part() {
        let text = r#"join("../docs/guides/{name}.md"); join("docs"); "documents/docs-old""#;
        assert_eq!(literals(text, "docs"), ["docs/guides/", "docs"]);
    }

    /// The inputs that are easy to lose: if one of these fails, the scan no
    /// longer sees how that crate reads the folder.
    #[test]
    fn the_real_workspace_has_its_known_readers() {
        let graph = load(&crate::workspace_root()).unwrap_or_default();
        for (name, dir) in [
            ("orewyn", "test/plugins"),
            ("orewyn", "bench"),
            ("orewyn", "wit"),
            ("orewyn", "templates"),
            ("orewyn-sdk", "docs"),
        ] {
            let found = graph.get(name).is_some_and(|m| m.reads.contains(dir));
            assert!(found, "{name} should read {dir}/");
        }
    }
}
