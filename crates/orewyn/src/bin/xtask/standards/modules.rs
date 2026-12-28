//! The module tree, as far as the files say it: which file declares which with
//! `mod name;`.

use std::collections::{BTreeMap, BTreeSet};

use super::sources::Source;

/// The Rust files by their path, and those that a `#[path]` names.
pub(super) struct Tree<'a> {
    files: BTreeMap<&'a str, &'a Source>,
    included: BTreeSet<String>,
}

impl<'a> Tree<'a> {
    pub(super) fn new(sources: &'a [Source]) -> Self {
        Self {
            files: sources.iter().map(|s| (s.path.as_str(), s)).collect(),
            included: sources.iter().flat_map(included).collect(),
        }
    }

    /// Whether a `#[path]` names the file, so that it may be a module of several crates.
    pub(super) fn is_included(&self, path: &str) -> bool {
        self.included.contains(path)
    }

    /// The files that declare the module in `path`. The root of a crate has none, and a
    /// file that no `mod` names has none.
    pub(super) fn parents(&self, path: &str) -> Vec<&'a Source> {
        let Some((dir, name)) = module(path) else {
            return Vec::new();
        };
        let declares = format!("mod {name};");
        ["/mod.rs", "/lib.rs", "/main.rs", ".rs"]
            .iter()
            .filter_map(|end| self.files.get(format!("{dir}{end}").as_str()))
            .filter(|parent| {
                parent
                    .text
                    .lines()
                    .any(|line| is_declaration(line, &declares))
            })
            .copied()
            .collect()
    }
}

/// The files that the `#[path]` attributes of `source` name, from the root.
fn included(source: &Source) -> impl Iterator<Item = String> {
    let folder = source
        .path
        .rsplit_once('/')
        .map_or("", |(folder, _)| folder);
    let named = source.text.lines().filter_map(|line| {
        let path = line.trim().strip_prefix("#[path = \"")?;
        path.strip_suffix("\"]")
    });
    named.map(move |path| {
        let mut parts: Vec<&str> = folder.split('/').collect();
        for part in path.split('/') {
            if part == ".." {
                parts.pop();
            } else {
                parts.push(part);
            }
        }
        parts.join("/")
    })
}

/// The folder that the parent of the module in `path` stands in or is named after, and
/// the name of the module. A root has no parent.
fn module(path: &str) -> Option<(&str, &str)> {
    let (dir, file) = path.rsplit_once('/')?;
    match file {
        "lib.rs" | "main.rs" => None,
        "mod.rs" => dir.rsplit_once('/'),
        _ => Some((dir, file.strip_suffix(".rs")?)),
    }
}

/// Whether `line` is `declares`, with or without a visibility.
fn is_declaration(line: &str, declares: &str) -> bool {
    line.trim()
        .strip_suffix(declares)
        .is_some_and(|before| before.is_empty() || before.starts_with("pub"))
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

    #[test]
    fn a_file_has_the_parents_that_declare_it() {
        let sources = [
            source("a/src/lib.rs", "pub mod b;\nmod c;\n"),
            source("a/src/b.rs", "pub(crate) mod d;\n"),
            source("a/src/b/d.rs", ""),
            source("a/src/c/mod.rs", "// mod e;\nmod not_e;\n"),
            source("a/src/c/e.rs", ""),
        ];
        let tree = Tree::new(&sources);
        let parents = |path: &str| -> Vec<&str> {
            let found = tree.parents(path);
            found.iter().map(|s| s.path.as_str()).collect()
        };
        assert_eq!(parents("a/src/b.rs"), ["a/src/lib.rs"]);
        assert_eq!(parents("a/src/b/d.rs"), ["a/src/b.rs"]);
        assert_eq!(parents("a/src/c/mod.rs"), ["a/src/lib.rs"]);
        assert!(parents("a/src/c/e.rs").is_empty());
        assert!(parents("a/src/lib.rs").is_empty());
    }

    #[test]
    fn a_path_names_a_file_from_the_folder_of_its_own_file() {
        let bench = "#[path = \"../tests/it/common/mod.rs\"]\nmod common;\n";
        let sources = [source("a/benches/speed.rs", bench)];
        let tree = Tree::new(&sources);
        assert!(tree.is_included("a/tests/it/common/mod.rs"));
        assert!(!tree.is_included("a/benches/speed.rs"));
    }
}
