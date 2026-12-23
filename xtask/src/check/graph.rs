//! The workspace crates: what each depends on and which top-level folders its
//! code reads. Both come from the files, so no table has to be kept up to date.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

/// The top-level folders that tests or builds of a crate can read.
pub(super) const INPUT_DIRS: [&str; 8] = [
    "bench",
    "docs",
    "examples",
    "plugins",
    "schema",
    "skills",
    "templates",
    "wit",
];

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
    let manifest = table(&root.join("Cargo.toml"))?;
    let members = manifest
        .get("workspace")
        .and_then(|w| w.get("members"))
        .and_then(toml::Value::as_array)
        .context("Cargo.toml has no workspace members")?;
    let mut graph = Graph::new();
    for path in members.iter().filter_map(toml::Value::as_str) {
        let dir = root.join(path);
        let doc = table(&dir.join("Cargo.toml"))?;
        let name = doc
            .get("package")
            .and_then(|p| p.get("name"))
            .and_then(toml::Value::as_str)
            .with_context(|| format!("{path} has no package name"))?;
        let mut member = Member {
            dir: format!("{path}/"),
            lib: dir.join("src/lib.rs").exists(),
            ..Member::default()
        };
        dependencies(&doc, &mut member);
        scan(&dir, &mut member.reads)?;
        graph.insert(name.to_owned(), member);
    }
    Ok(graph)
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
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n != "target") {
                scan(&path, reads)?;
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            let text = fs::read_to_string(&path)?;
            let code = code(&text);
            reads.extend(INPUT_DIRS.iter().filter(|d| names(&code, d)));
        }
    }
    Ok(())
}

/// `text` without its comment lines, which link to documents and plugins.
fn code(text: &str) -> String {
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
        assert!(names("root.join(\"plugins\")", "plugins"));
        assert!(!names("the plugins of a world", "plugins"));
    }

    /// The inputs that are easy to lose: if one of these fails, the scan no
    /// longer sees how that crate reads the folder.
    #[test]
    fn the_real_workspace_has_its_known_readers() {
        let graph = load(&crate::workspace_root()).unwrap_or_default();
        for (name, dir) in [
            ("orewyn", "plugins"),
            ("orewyn", "examples"),
            ("orewyn-bench", "bench"),
            ("orewyn-plugin", "wit"),
            ("orewyn-host", "wit"),
            ("orewyn-sdk", "docs"),
            ("cargo-orewyn", "templates"),
        ] {
            let found = graph.get(name).is_some_and(|m| m.reads.contains(dir));
            assert!(found, "{name} should read {dir}/");
        }
    }
}
