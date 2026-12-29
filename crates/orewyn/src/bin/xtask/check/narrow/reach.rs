//! Which modules of a test binary a change can reach: those that name a changed
//! module, those that name one of them, and so on. Each test runs in a process of
//! its own, so a module can change another only through what that one names.

use std::collections::{BTreeMap, BTreeSet};

use super::names::{self, Names, Path};
use super::{Files, module};

/// The names that a module can use without a path, and what they stand for.
type Scope = BTreeMap<String, BTreeSet<Path>>;

/// The modules of one test binary, and which others use each.
pub(super) struct Modules {
    known: BTreeSet<Path>,
    users: BTreeMap<Path, BTreeSet<Path>>,
    /// The modules that define a macro.
    macros: BTreeSet<Path>,
}

impl Modules {
    /// Reads the files under `root`, the folder of `main.rs`.
    pub(super) fn read(files: &dyn Files, root: &str) -> Self {
        let mut all = BTreeMap::new();
        for file in files.under(root) {
            let at = path_of(&file[root.len()..]);
            if !at.is_empty() {
                all.insert(at, names::read(&files.text(&file)));
            }
        }
        let scopes = scopes(&all);
        let mut modules = Self {
            known: all.keys().cloned().collect(),
            users: BTreeMap::new(),
            macros: BTreeSet::new(),
        };
        for (at, names) in &all {
            if names.macros {
                modules.macros.insert(at.clone());
            }
            for path in &names.paths {
                for used in absolute(at, names, &scopes[at], path) {
                    modules.add_use(at, &used);
                }
            }
            // Who uses a type also uses what another module implements for it.
            for path in &names.foreign {
                for ty in absolute(at, names, &scopes[at], path) {
                    if let Some(home) = modules.home(&ty) {
                        modules.users.entry(at.clone()).or_default().insert(home);
                    }
                }
            }
        }
        modules
    }

    /// The module that holds `path`: its longest start that is a module.
    fn home(&self, path: &[String]) -> Option<Path> {
        (1..=path.len())
            .rev()
            .map(|length| path[..length].to_vec())
            .find(|start| self.known.contains(start))
    }

    fn add_use(&mut self, user: &Path, path: &[String]) {
        if let Some(home) = self.home(path).filter(|home| home != user) {
            self.users.entry(home).or_default().insert(user.clone());
        }
    }

    /// The modules that a change of the file `inner` reaches, itself included.
    /// `None` is every module: a macro goes by its bare name.
    pub(super) fn reached(&self, inner: &str) -> Option<BTreeSet<Path>> {
        let mut waiting = vec![path_of(inner)];
        let mut reached = BTreeSet::new();
        while let Some(next) = waiting.pop() {
            if next.is_empty() || self.macros.contains(&next) {
                return None;
            }
            if reached.insert(next.clone()) {
                waiting.extend(self.users.get(&next).into_iter().flatten().cloned());
            }
        }
        Some(reached)
    }
}

fn path_of(inner: &str) -> Path {
    let path = module(inner);
    let names = path.split("::").filter(|name| !name.is_empty());
    names.map(str::to_owned).collect()
}

/// What each module can name without a path: its children and imports, and for a
/// glob import all that the other module can name.
fn scopes(all: &BTreeMap<Path, Names>) -> BTreeMap<Path, Scope> {
    let mut scopes: BTreeMap<Path, Scope> = BTreeMap::new();
    for (at, names) in all {
        let scope = scopes.entry(at.clone()).or_default();
        for child in &names.children {
            let path = [at.as_slice(), std::slice::from_ref(child)].concat();
            scope.entry(child.clone()).or_default().insert(path);
        }
    }
    // An import can go through another one, so this repeats until nothing is new.
    // A name that is made of itself would grow for ever: no real path is so long.
    loop {
        let found: Vec<_> = all
            .iter()
            .flat_map(|(at, names)| imported(at, names, &scopes))
            .collect();
        let mut grew = false;
        for (at, name, path) in found {
            if path.len() < 16
                && let Some(scope) = scopes.get_mut(at)
            {
                grew |= scope.entry(name).or_default().insert(path);
            }
        }
        if !grew {
            return scopes;
        }
    }
}

/// What the imports of the module `at` bring into it, with the scopes so far.
fn imported<'a>(
    at: &'a Path,
    names: &Names,
    scopes: &BTreeMap<Path, Scope>,
) -> Vec<(&'a Path, String, Path)> {
    let mut found = Vec::new();
    for import in &names.imports {
        for path in absolute(at, names, &scopes[at], &import.path) {
            if import.name != "*" {
                found.push((at, import.name.clone(), path));
            } else if let Some(other) = scopes.get(&path) {
                let pairs = other
                    .iter()
                    .flat_map(|(name, paths)| paths.iter().map(move |path| (name, path)));
                found.extend(pairs.map(|(name, path)| (at, name.clone(), path.clone())));
            }
        }
    }
    found
}

/// What `path` in the module `at` can mean, from the root of the binary. Empty
/// for a path into another crate.
fn absolute(at: &[String], names: &Names, scope: &Scope, path: &[String]) -> Vec<Path> {
    let Some(first) = path.first() else {
        return Vec::new();
    };
    match first.as_str() {
        "crate" => vec![path[1..].to_vec()],
        "self" => vec![[at, &path[1..]].concat()],
        "super" => {
            let up = path.iter().take_while(|name| *name == "super").count();
            let from = |levels| [&at[..at.len().saturating_sub(levels)], &path[up..]].concat();
            let mut out = vec![from(up)];
            if names.nested {
                out.push(from(up - 1));
            }
            out
        }
        name => scope
            .get(name)
            .into_iter()
            .flatten()
            .map(|start| [start, &path[1..]].concat())
            .collect(),
    }
}
