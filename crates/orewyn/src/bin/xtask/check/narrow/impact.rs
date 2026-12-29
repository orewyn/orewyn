//! What each changed path reaches: crates to test whole, and single test modules.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::super::affected::{STATIC_ONLY, starts_with_any};
use super::super::graph::{self, Graph, INPUT_DIRS, Member, PLUGINS, literals};
use super::reach::Modules;
use super::{Files, Tests, is_markdown};

/// A file of a crate, and the paths below one folder that its text names.
struct Reader {
    package: String,
    file: String,
    paths: Vec<String>,
}

/// What the changed paths reach so far.
pub(super) struct Impact<'a> {
    graph: &'a Graph,
    files: &'a dyn Files,
    pub(super) tests: Tests,
    /// The crates whose code or compiled inputs changed.
    pub(super) built: BTreeSet<String>,
    pub(super) everything: bool,
    /// The test binaries read so far, by their folder.
    binaries: BTreeMap<String, Modules>,
    /// The files that name a folder of inputs, with the paths that they name.
    inputs: BTreeMap<String, Vec<Reader>>,
    /// The plugins whose readers were looked for.
    plugins: BTreeSet<String>,
}

impl<'a> Impact<'a> {
    pub(super) const fn new(graph: &'a Graph, files: &'a dyn Files) -> Self {
        Self {
            graph,
            files,
            tests: Tests {
                packages: BTreeSet::new(),
                targets: BTreeSet::new(),
                filters: BTreeSet::new(),
                docs: BTreeSet::new(),
            },
            built: BTreeSet::new(),
            everything: false,
            binaries: BTreeMap::new(),
            inputs: BTreeMap::new(),
            plugins: BTreeSet::new(),
        }
    }

    pub(super) fn path(&mut self, path: &str) {
        let guide = path.starts_with("docs/guides/");
        let unread = starts_with_any(path, &STATIC_ONLY) && !guide;
        if unread || (is_markdown(path) && !path.contains('/')) {
            return;
        }
        if let Some(plugin) = path.strip_prefix("test/plugins/") {
            self.plugin(plugin);
        } else if let Some((name, member)) =
            self.graph.iter().find(|(_, m)| path.starts_with(&m.dir))
        {
            self.member(name, member, &path[member.dir.len()..]);
        } else if let Some(dir) = [&INPUT_DIRS[..], &[".github"]]
            .concat()
            .iter()
            .find(|dir| path.strip_prefix(**dir).is_some_and(|r| r.starts_with('/')))
        {
            self.input(dir, path);
        } else {
            self.everything = true;
        }
    }

    /// A changed file `path` below the folder `dir` of inputs. A file whose text
    /// names it, or a folder that it is in, counts as changed too.
    fn input(&mut self, dir: &str, path: &str) {
        let (graph, files) = (self.graph, self.files);
        let readers = self.inputs.entry(dir.to_owned());
        let readers = readers.or_insert_with_key(|dir| readers_below(dir, graph, files));
        let named = |reader: &&Reader| reader.paths.iter().any(|start| path.starts_with(start));
        let found: Vec<(String, String)> = readers
            .iter()
            .filter(named)
            .map(|reader| (reader.package.clone(), reader.file.clone()))
            .collect();
        for (name, file) in found {
            match graph.get(&name) {
                // A guide is a doc comment, which no other crate compiles.
                Some(member)
                    if dir == "docs"
                        && file.starts_with("src/")
                        && !file.starts_with("src/bin/") =>
                {
                    self.tests.add_suite(&name, member);
                }
                Some(member) => self.member(&name, member, &file),
                None => {}
            }
        }
    }

    /// A changed file of a crate, `inside` its folder.
    fn member(&mut self, name: &str, member: &Member, inside: &str) {
        if let Some(rest) = inside.strip_prefix("tests/") {
            self.test_file(name, member, rest);
        } else if let Some(rest) = inside.strip_prefix("src/bin/").filter(|_| member.lib) {
            let bin = rest.split('/').next().unwrap_or(rest);
            let bin = bin.trim_end_matches(".rs");
            self.tests
                .add(name, format!("--bin={bin}"), &format!("binary({bin})"));
            // Cargo gives a test the path of a binary in this variable.
            let variable = format!("\"CARGO_BIN_EXE_{bin}\"");
            self.test_readers(|text| text.contains(&variable));
        } else if inside.starts_with("src/") && member.lib && is_unit_test(inside) {
            // Compiled into the unit tests of this crate and nothing else.
            self.tests.add(name, "--lib".to_owned(), "kind(lib)");
        } else if !inside.starts_with("benches/") && !is_markdown(inside) {
            self.built.insert(name.to_owned());
        }
    }

    /// A changed file under `tests/`: the modules of its binary that reach it.
    fn test_file(&mut self, name: &str, member: &Member, rest: &str) {
        let dir = &member.dir;
        let Some((target, inner)) = rest.split_once('/') else {
            let target = rest.trim_end_matches(".rs");
            return self.whole_binary(name, target);
        };
        if !self.files.exists(&format!("{dir}tests/{target}/main.rs")) {
            // Data beside the binaries, which another crate can read too.
            let read = |text: &str| literals(text, target).iter().any(|l| rest.starts_with(l));
            if !self.test_readers(read) {
                self.built.insert(name.to_owned());
            }
            return;
        }
        let root = format!("{dir}tests/{target}/");
        let is_module = Path::new(inner).extension().is_some_and(|e| e == "rs");
        let files = self.files;
        let modules = self.binaries.entry(root);
        let modules = modules.or_insert_with_key(|root| Modules::read(files, root));
        match modules.reached(inner).filter(|_| is_module) {
            Some(modules) => {
                for module in modules {
                    let filter = format!("binary({target}) & test(/^{}::/)", module.join("::"));
                    self.tests.add(name, format!("--test={target}"), &filter);
                }
            }
            None => self.whole_binary(name, target),
        }
    }

    fn whole_binary(&mut self, name: &str, target: &str) {
        self.tests.add(
            name,
            format!("--test={target}"),
            &format!("binary({target})"),
        );
    }

    /// A changed test plugin: whatever names its package. A test can also load
    /// every plugin, so one that nothing names runs all that load any.
    fn plugin(&mut self, inside: &str) {
        let mut folder = inside;
        while let Some((parent, _)) = folder.rsplit_once('/') {
            folder = parent;
            let manifest = self.files.text(&format!("{PLUGINS}/{folder}/Cargo.toml"));
            let name = manifest.lines().find_map(|l| l.strip_prefix("name = \""));
            if let Some(name) = name.map(|n| n.trim_end_matches('"')) {
                if !self.plugins.insert(name.to_owned()) {
                    return;
                }
                let file = name.replace('-', "_");
                if self.readers(|text| text.contains(name) || text.contains(&file)) {
                    return;
                }
            }
        }
        let loads = self.graph.iter().filter(|(_, m)| m.reads.contains(PLUGINS));
        self.built.extend(loads.map(|(name, _)| name.clone()));
    }

    /// Treats every file whose text `reads` a changed input as changed, and says
    /// whether there is one.
    fn readers(&mut self, reads: impl Fn(&str) -> bool) -> bool {
        self.read_under("", reads)
    }

    /// The same for the files of integration tests alone.
    fn test_readers(&mut self, reads: impl Fn(&str) -> bool) -> bool {
        self.read_under("tests/", reads)
    }

    fn read_under(&mut self, folder: &str, reads: impl Fn(&str) -> bool) -> bool {
        let mut found = false;
        for (name, member) in self.graph {
            for path in self.files.under(&format!("{}{folder}", member.dir)) {
                if reads(&graph::code(&self.files.text(&path))) {
                    found = true;
                    self.member(name, member, &path[member.dir.len()..]);
                }
            }
        }
        found
    }
}

/// The files of every crate that name a path below `dir`.
fn readers_below(dir: &str, graph: &Graph, files: &dyn Files) -> Vec<Reader> {
    let mut readers = Vec::new();
    for (package, member) in graph {
        for path in files.under(&member.dir) {
            let paths = literals(&graph::code(&files.text(&path)), dir);
            if !paths.is_empty() {
                readers.push(Reader {
                    package: package.clone(),
                    file: path[member.dir.len()..].to_owned(),
                    paths,
                });
            }
        }
    }
    readers
}

/// Whether a source file holds only unit tests, by the names that they have here.
fn is_unit_test(inside: &str) -> bool {
    inside.ends_with("/tests.rs") || inside.contains("/tests/")
}
