//! Scores a task folder: `cargo orewyn test` of each project, then the task's criteria on
//! the manifests and tests.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use orewyn::plugin::Manifest;

use super::tasks::Task;
use crate::cargo_orewyn;

/// What a tool can read of a solution.
#[derive(Default)]
pub struct Facts {
    /// The roots of the projects: each `Cargo.toml` with `[workspace]`.
    pub projects: Vec<PathBuf>,
    pub manifests: Vec<Manifest>,
    /// The folder and manifest of each plugin, as in `manifests`.
    pub folders: Vec<PathBuf>,
    /// The text of every `.rs` file in a `tests/` folder.
    pub tests: String,
    /// Each `orewyn.toml` that does not parse.
    pub broken: Vec<String>,
}

impl Facts {
    pub fn read(dir: &Path) -> Result<Self> {
        let mut facts = Self::default();
        facts.walk(dir, false)?;
        facts.projects.sort();
        Ok(facts)
    }

    fn walk(&mut self, dir: &Path, in_tests: bool) -> Result<()> {
        for entry in fs::read_dir(dir).with_context(|| dir.display().to_string())? {
            let entry = entry?;
            let (path, kind) = (entry.path(), entry.file_type()?);
            let name = entry.file_name().to_string_lossy().into_owned();
            // Links (the skill folders), build output and the installed skills are not
            // the agent's work.
            if kind.is_dir() && !matches!(name.as_str(), "target" | "skills") {
                self.walk(&path, in_tests || name == "tests")?;
            } else if kind.is_file() {
                let text = fs::read_to_string(&path).unwrap_or_default();
                match name.as_str() {
                    "Cargo.toml" if text.lines().any(|l| l.trim() == "[workspace]") => {
                        self.projects.push(dir.to_path_buf());
                    }
                    "orewyn.toml" => self.manifest(&path, &text),
                    _ if in_tests && path.extension().is_some_and(|e| e == "rs") => {
                        self.tests.push_str(&text);
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }

    fn manifest(&mut self, path: &Path, text: &str) {
        let parsed = orewyn::plugin::documents_from_orewyn_toml(text)
            .and_then(|docs| orewyn::plugin::manifests_from_section(docs.as_bytes()));
        match parsed {
            Ok(found) => {
                let folder = path.parent().unwrap_or(path).to_path_buf();
                self.folders.extend(found.iter().map(|_| folder.clone()));
                self.manifests.extend(found);
            }
            Err(e) => self.broken.push(format!("{}: {e}", path.display())),
        }
    }

    /// Writes the task's hidden test into each crate it applies to; returns the files.
    fn add_hidden_test(&self, task: &Task) -> Result<Vec<PathBuf>> {
        let mut added = Vec::new();
        let Some((applies, source)) = task.hidden else {
            return Ok(added);
        };
        for (manifest, folder) in self.manifests.iter().zip(&self.folders) {
            let file = folder.join("tests/zz_skill_eval.rs");
            if applies(manifest) && !added.contains(&file) {
                fs::create_dir_all(folder.join("tests"))?;
                fs::write(&file, source)?;
                added.push(file);
            }
        }
        Ok(added)
    }

    /// The criteria of a task, apart from the build, with whether each holds.
    pub fn score(&self, task: &Task) -> Vec<(&'static str, bool)> {
        let mut out = vec![
            ("every orewyn.toml parses", self.broken.is_empty()),
            ("there is a test", self.tests.contains("#[test]")),
        ];
        out.extend(task.expect.iter().map(|(what, holds)| (*what, holds(self))));
        out
    }
}

pub fn run(root: &Path, task: &Task, dir: &Path) -> Result<()> {
    let facts = Facts::read(dir)?;
    cargo_orewyn::build(root)?;
    let added = facts.add_hidden_test(task)?;
    let mut builds = !facts.projects.is_empty();
    for project in &facts.projects {
        let out = cargo_orewyn::run(root, project, &["test"])?;
        if !out.status.success() {
            builds = false;
            eprintln!("{}:\n{}", project.display(), cargo_orewyn::text(&out));
        }
    }
    for file in added {
        fs::remove_file(&file).with_context(|| file.display().to_string())?;
    }
    for broken in &facts.broken {
        eprintln!("{broken}");
    }
    let mut results = vec![(
        "`cargo orewyn test` passes in every project, hidden test included",
        builds,
    )];
    results.extend(facts.score(task));
    for (what, holds) in &results {
        eprintln!("{} {what}", if *holds { "PASS" } else { "FAIL" });
    }
    let passed = results.iter().filter(|(_, holds)| *holds).count();
    eprintln!("score: {passed}/{}", results.len());
    eprintln!(
        "by hand: did the right skill load, and which wrong APIs, keys or commands were used?"
    );
    ensure!(passed == results.len(), "the task does not pass");
    Ok(())
}
