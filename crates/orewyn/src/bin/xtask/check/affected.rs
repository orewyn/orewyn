//! What a change can break, for `cargo xtask check --changed`: the crates to
//! lint, the tests of the changed files and the slow steps to run. The rules
//! only look at paths and file text, so
//! the same change always gives the same selection. A path no rule knows
//! lints every crate.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

use anyhow::{Result, ensure};

use super::graph::{self, Graph, INPUT_DIRS};
use super::narrow::{self, Checkout, Files, Tests};

/// Folders whose files are compiled into the crates that read them, so the
/// dependents of those crates change too.
const COMPILED: [&str; 3] = ["bench", "schema", "wit"];

/// The changed paths that the templates step covers.
const TEMPLATES: [&str; 3] = [
    "templates/",
    "crates/orewyn/src/bin/cargo-orewyn/",
    "crates/orewyn/src/bin/xtask/templates.rs",
];

/// Paths that only the static checks read.
const STATIC_ONLY: [&str; 8] = [
    ".claude/",
    ".githooks/",
    "docs/",
    "test/fuzz/",
    "tools/test-guard-plugin/",
    ".gitignore",
    ".copier-answers.yml",
    "LICENSE",
];

/// A slow step that runs beside the lints and tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Step {
    /// Build the test and first-party plugins, which tests load.
    Plugins,
    Templates,
    SkillExamples,
}

/// The crates and steps of one check run.
pub(super) struct Selection {
    /// `None` is the whole workspace.
    crates: Option<BTreeSet<String>>,
    /// The changed paths; `None` is every path.
    changed: Option<Vec<String>>,
    /// `None` is every test.
    pub(super) tests: Option<Tests>,
    pub(super) steps: BTreeSet<Step>,
}

impl Selection {
    /// Everything: `cargo xtask check` without `--changed`.
    pub(super) fn full() -> Self {
        Self {
            crates: None,
            changed: None,
            tests: None,
            steps: BTreeSet::from([Step::Plugins, Step::Templates, Step::SkillExamples]),
        }
    }

    pub(super) fn tests_anything(&self) -> bool {
        let none = Tests::default();
        self.tests.as_ref() != Some(&none) || !self.steps.is_empty()
    }

    /// Whether a changed path holds one of `parts`, so that a slow static
    /// check of those paths must run.
    pub(super) fn touches(&self, parts: &[&str]) -> bool {
        self.changed.as_ref().is_none_or(|paths| {
            paths
                .iter()
                .any(|path| parts.iter().any(|part| path.contains(part)))
        })
    }

    /// The cargo package arguments, or `None` when no crate is selected.
    pub(super) fn packages(&self) -> Option<Vec<&str>> {
        arguments(self.crates.as_ref())
    }
}

fn arguments(crates: Option<&BTreeSet<String>>) -> Option<Vec<&str>> {
    match crates {
        None => Some(vec!["--workspace"]),
        Some(set) if set.is_empty() => None,
        Some(set) => Some(set.iter().flat_map(|c| ["-p", c.as_str()]).collect()),
    }
}

/// The selection for everything that differs from where the branch left
/// `origin/main`, uncommitted and new files included.
pub(super) fn since_main(root: &Path) -> Result<Selection> {
    let Ok(base) = git(root, &["merge-base", "origin/main", "HEAD"]) else {
        eprintln!("check: no origin/main to compare with, checking everything");
        return Ok(Selection::full());
    };
    let mut changed = git(root, &["diff", "--name-only", "--no-renames", base.trim()])?;
    changed.push_str(&git(root, &["ls-files", "--others", "--exclude-standard"])?);
    let changed: Vec<&str> = changed.lines().collect();
    let selection = select(&changed, &graph::load(root)?, &Checkout(root));
    report(changed.len(), &selection);
    Ok(selection)
}

fn git(root: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("git").current_dir(root).args(args).output()?;
    ensure!(output.status.success(), "git {} failed", args.join(" "));
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn report(files: usize, selection: &Selection) {
    let crates = selection
        .crates
        .as_ref()
        .map_or_else(|| "all".to_owned(), |c| format!("{c:?}"));
    let tests = selection.tests.as_ref().map_or(0, |t| t.filters.len());
    eprintln!(
        "check: {files} changed files; lint {crates}; {tests} test filters; steps {:?}",
        selection.steps
    );
}

/// The crates that the changed paths reach.
#[derive(Default)]
struct Hit {
    /// Their code or compiled inputs changed: dependents are affected too.
    built: BTreeSet<String>,
    /// Only files they read at test time changed.
    read: BTreeSet<String>,
    unknown: bool,
}

fn classify(path: &str, graph: &Graph, hit: &mut Hit) {
    if let Some((name, _)) = graph.iter().find(|(_, m)| path.starts_with(&m.dir)) {
        hit.built.insert(name.clone());
        return;
    }
    let top = path.split_once('/').map_or("", |(top, _)| top);
    let input = INPUT_DIRS.iter().find(|dir| {
        path.strip_prefix(**dir)
            .is_some_and(|rest| rest.starts_with('/'))
    });
    let sdk_guide = path.starts_with("docs/guides/");
    if let Some(&dir) = input
        && (dir != "docs" || sdk_guide)
    {
        let readers = graph.iter().filter(|(_, m)| m.reads.contains(dir));
        let target = if COMPILED.contains(&dir) {
            &mut hit.built
        } else {
            &mut hit.read
        };
        target.extend(readers.map(|(name, _)| name.clone()));
    } else if !(starts_with_any(path, &STATIC_ONLY) || (top.is_empty() && is_markdown(path))) {
        hit.unknown = true;
    }
}

fn is_markdown(path: &str) -> bool {
    Path::new(path).extension().is_some_and(|e| e == "md")
}

/// `seeds` and every crate that depends on one of them, then the crates whose
/// tests use one of those.
fn dependents(seeds: BTreeSet<String>, graph: &Graph) -> BTreeSet<String> {
    let mut all = seeds;
    loop {
        let more: Vec<String> = graph
            .iter()
            .filter(|(name, m)| !all.contains(*name) && !m.deps.is_disjoint(&all))
            .map(|(name, _)| name.clone())
            .collect();
        if more.is_empty() {
            break;
        }
        all.extend(more);
    }
    let testers: Vec<String> = graph
        .iter()
        .filter(|(_, m)| !m.dev_deps.is_disjoint(&all))
        .map(|(name, _)| name.clone())
        .collect();
    all.extend(testers);
    all
}

fn select(changed: &[&str], graph: &Graph, files: &dyn Files) -> Selection {
    let mut hit = Hit::default();
    for path in changed {
        classify(path, graph, &mut hit);
    }
    let mut crates = dependents(hit.built, graph);
    crates.extend(hit.read);
    if hit.unknown {
        crates = graph.keys().cloned().collect();
    }
    let tests = narrow::select(changed, graph, files);
    let touched = |prefixes: &[&str]| changed.iter().any(|p| starts_with_any(p, prefixes));
    // A selected test can load a test plugin, which must be built first.
    let loads_plugins = tests.targets.iter().any(|t| t.starts_with("--test"))
        && tests.packages.iter().any(|c| {
            graph
                .get(c)
                .is_some_and(|m| m.reads.contains("test/plugins"))
        });
    let steps = [
        (Step::Plugins, loads_plugins || touched(&["test/plugins/"])),
        (Step::Templates, touched(&TEMPLATES)),
        (
            Step::SkillExamples,
            changed.iter().any(|p| is_skill_example(p)),
        ),
    ];
    Selection {
        steps: steps.into_iter().filter(|s| s.1).map(|s| s.0).collect(),
        changed: Some(changed.iter().map(|&p| p.to_owned()).collect()),
        tests: Some(tests),
        crates: Some(crates),
    }
}

/// Whether `path` is part of a skill's example, not only its text.
fn is_skill_example(path: &str) -> bool {
    path.starts_with("skills/") && path.contains("/examples/")
}

fn starts_with_any(path: &str, prefixes: &[&str]) -> bool {
    prefixes.iter().any(|prefix| path.starts_with(prefix))
}

#[cfg(test)]
mod tests;
