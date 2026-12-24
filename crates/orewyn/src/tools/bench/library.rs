//! The committed scenario and behaviour files.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::tools::bench::behaviour::Behaviour;
use crate::tools::bench::error::BenchError;
use crate::tools::bench::scenario::Scenario;

/// Every scenario and behaviour under `bench/`.
#[derive(Debug, Clone, Default)]
pub struct Library {
    /// The repository root.
    pub root: PathBuf,
    /// Scenarios by ID.
    pub scenarios: BTreeMap<String, Scenario>,
    /// Behaviours by ID.
    pub behaviours: BTreeMap<String, Behaviour>,
}

impl Library {
    /// Reads `bench/scenarios/*.toml` and `bench/behaviours/*.toml` under `root`.
    ///
    /// # Errors
    ///
    /// Fails if a file cannot be read or parsed, naming the file.
    pub fn load(root: &Path) -> Result<Self, BenchError> {
        let mut lib = Self {
            root: root.to_owned(),
            ..Self::default()
        };
        for path in files(&root.join("bench/behaviours"))? {
            let b = Behaviour::parse(&std::fs::read_to_string(&path)?)
                .map_err(|e| BenchError::Format(format!("{}: {e}", path.display())))?;
            lib.behaviours.insert(b.id.clone(), b);
        }
        for path in files(&root.join("bench/scenarios"))? {
            let s = Scenario::parse(&std::fs::read_to_string(&path)?)
                .map_err(|e| BenchError::Format(format!("{}: {e}", path.display())))?;
            for g in &s.group {
                if !lib.behaviours.contains_key(&g.behaviour) {
                    return Err(BenchError::Format(format!(
                        "{}: no behaviour {:?}",
                        path.display(),
                        g.behaviour
                    )));
                }
            }
            lib.scenarios.insert(s.id.clone(), s);
        }
        Ok(lib)
    }

    /// The scenario called `id`.
    ///
    /// # Errors
    ///
    /// Fails if there is none, and lists the ones there are.
    pub fn scenario(&self, id: &str) -> Result<&Scenario, BenchError> {
        self.scenarios.get(id).ok_or_else(|| {
            let known: Vec<&str> = self.scenarios.keys().map(String::as_str).collect();
            BenchError::Format(format!("no scenario {id:?}; known: {}", known.join(", ")))
        })
    }
}

fn files(dir: &Path) -> Result<Vec<PathBuf>, BenchError> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir)?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "toml"))
        .collect();
    out.sort();
    Ok(out)
}

/// The repository root: the nearest folder above the working directory that
/// holds `bench/scenarios`.
///
/// # Errors
///
/// Fails if there is none.
pub fn find_root() -> Result<PathBuf, BenchError> {
    let mut dir = std::env::current_dir()?;
    loop {
        if dir.join("bench/scenarios").is_dir() {
            return Ok(dir);
        }
        if !dir.pop() {
            return Err(BenchError::Format(
                "no `bench/scenarios` above the working directory".into(),
            ));
        }
    }
}
