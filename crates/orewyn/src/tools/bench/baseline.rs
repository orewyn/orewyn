//! Baselines: unit costs of a run, kept on the machine
//! ([ADR-0050](../../../docs/adr/ADR-0050-baselines-on-the-machine.md)).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sysinfo::System;

use crate::tools::bench::analysis::Analysis;
use crate::tools::bench::error::BenchError;

/// The machine, as far as it changes the numbers.
#[must_use]
pub fn fingerprint() -> String {
    let (cpu, cores) = System::new().map_or_else(
        |_| (String::from("unknown"), 0),
        |mut s| {
            s.refresh_cpu_all();
            (
                s.cpus()
                    .first()
                    .map(|c| c.brand().to_owned())
                    .unwrap_or_default(),
                s.cpus().len(),
            )
        },
    );
    let memory_gib = System::new().map_or(0, |mut s| {
        s.refresh_memory();
        s.total_memory() >> 30
    });
    format!(
        "{cpu} / {cores} cores / {memory_gib} GiB / {}",
        std::env::consts::OS
    )
}

/// Unit costs by scenario and metric.
pub type UnitCosts = BTreeMap<String, BTreeMap<String, f64>>;

/// A baseline file.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Baseline {
    /// The machine it was made on.
    pub machine: String,
    /// The commit it ran on.
    pub commit: String,
    /// Unit costs of the gate runs (what the gate compares with).
    pub gate: UnitCosts,
    /// Unit costs of the full runs.
    pub full: UnitCosts,
}

/// The unit costs of an analysis.
#[must_use]
pub fn unit_costs(a: &Analysis) -> BTreeMap<String, f64> {
    a.curves
        .iter()
        .map(|c| (c.metric.clone(), c.unit_cost))
        .collect()
}

/// The path of this machine's baseline. The suffix names the build whose costs
/// the gate section holds, so a baseline of another build is never compared with.
#[must_use]
pub fn path(root: &Path, machine: &str) -> PathBuf {
    let hash = crate::model::hash_bytes(machine.as_bytes());
    root.join("target/orewyn-bench/baselines")
        .join(format!("{hash:016x}-gate.json"))
}

impl Baseline {
    /// Reads this machine's baseline, if there is one.
    ///
    /// # Errors
    ///
    /// Fails if the file exists and is not a baseline.
    pub fn load(root: &Path, machine: &str) -> Result<Option<Self>, BenchError> {
        let Ok(bytes) = std::fs::read(path(root, machine)) else {
            return Ok(None);
        };
        serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|e| BenchError::Format(format!("baseline: {e}")))
    }

    /// Writes the baseline. Only `--accept` calls this.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be written.
    pub fn save(&self, root: &Path) -> Result<PathBuf, BenchError> {
        let file = path(root, &self.machine);
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let json =
            serde_json::to_vec_pretty(self).map_err(|e| BenchError::Format(e.to_string()))?;
        std::fs::write(&file, json)?;
        Ok(file)
    }
}

/// The commit that the working tree is on, or `unknown`.
#[must_use]
pub fn commit(root: &Path) -> String {
    std::process::Command::new("git")
        .current_dir(root)
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map_or_else(|| "unknown".into(), |s| s.trim().to_owned())
}
