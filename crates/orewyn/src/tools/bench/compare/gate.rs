//! `bench/compare.toml`: the target ratio and the ratios that must not be lost.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

use super::report::Comparison;
use crate::tools::bench::error::BenchError;

/// The committed expectations of the comparison.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Floors {
    /// The ratio every metric should reach.
    pub target: f64,
    /// The ratio to strive for.
    pub stretch: f64,
    /// The ratio that each metric holds today and must not fall below.
    pub floors: BTreeMap<String, f64>,
}

/// What the ratios say.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Verdict {
    /// Metrics below their floor, or without a sample.
    pub below_floor: Vec<String>,
    /// One line for each compared metric.
    pub standing: Vec<String>,
    /// Metrics below the target ratio.
    pub below_target: usize,
    /// Whether a metric below the target fails the run.
    pub require_target: bool,
}

impl Verdict {
    /// Whether the comparison passes.
    #[must_use]
    pub fn passed(&self) -> bool {
        self.below_floor.is_empty() && !(self.require_target && self.below_target > 0)
    }
}

impl Floors {
    /// Reads the file.
    ///
    /// # Errors
    ///
    /// Fails if it cannot be read or parsed.
    pub fn load(path: &Path) -> Result<Self, BenchError> {
        let text = std::fs::read_to_string(path)?;
        toml::from_str(&text).map_err(|e| BenchError::Instance(format!("{}: {e}", path.display())))
    }

    /// Judges the ratios of `comparison`.
    #[must_use]
    pub fn judge(&self, comparison: &Comparison, require_target: bool) -> Verdict {
        let ratios: BTreeMap<&str, f64> = comparison.ratios().collect();
        let mut verdict = Verdict {
            require_target,
            ..Verdict::default()
        };
        for (metric, ratio) in &ratios {
            let standing = if *ratio >= self.stretch {
                "meets the stretch"
            } else if *ratio >= self.target {
                "meets the target"
            } else {
                verdict.below_target += 1;
                "below the target"
            };
            verdict
                .standing
                .push(format!("{metric}: {ratio:.2}x, {standing}"));
        }
        for (metric, floor) in &self.floors {
            match ratios.get(metric.as_str()) {
                Some(r) if r >= floor => {}
                Some(r) => verdict
                    .below_floor
                    .push(format!("{metric}: {r:.2}x is below its floor {floor}x")),
                None => verdict.below_floor.push(format!("{metric}: not measured")),
            }
        }
        verdict
    }
}

#[cfg(test)]
mod tests;
