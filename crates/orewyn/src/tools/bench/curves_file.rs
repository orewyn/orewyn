//! `bench/curves.toml`: the expected growth class of each scenario and
//! metric, and the margins of the gate.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::tools::bench::curve::Class;
use crate::tools::bench::error::BenchError;
use crate::tools::bench::metric::Kind;

/// How much a unit cost may rise over its baseline, in percent.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Margins {
    /// Packets and bytes.
    pub counter: f64,
    /// Allocations and allocated bytes.
    pub allocation: f64,
    /// Durations.
    pub time: f64,
    /// Memory.
    pub memory: f64,
}

impl Margins {
    /// The margin for a metric kind.
    #[must_use]
    pub const fn of(&self, kind: Kind) -> f64 {
        match kind {
            Kind::Counter => self.counter,
            Kind::Allocation => self.allocation,
            Kind::Time => self.time,
            Kind::Memory => self.memory,
        }
    }
}

/// The expectations for one scenario.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Expected {
    /// The class of every metric not named below.
    pub default: Class,
    /// Margins for this scenario instead of the global ones.
    pub margins: Option<Margins>,
    /// The class of single metrics.
    #[serde(flatten)]
    pub metrics: BTreeMap<String, Class>,
}

/// The file.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Curves {
    /// The file format version.
    pub format: u32,
    /// The margins of the gate.
    pub margins: Margins,
    /// Expectations by scenario ID.
    pub scenario: BTreeMap<String, Expected>,
}

impl Curves {
    /// Reads and checks the file.
    ///
    /// # Errors
    ///
    /// Fails if it is missing or malformed.
    pub fn load(path: &Path) -> Result<Self, BenchError> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| BenchError::Format(format!("{}: {e}", path.display())))?;
        Self::parse(&text).map_err(|e| BenchError::Format(format!("{}: {e}", path.display())))
    }

    /// Parses the text of the file.
    ///
    /// # Errors
    ///
    /// Fails on a malformed file or an unknown metric name.
    pub fn parse(text: &str) -> Result<Self, BenchError> {
        let c: Self = toml::from_str(text).map_err(|e| BenchError::Format(e.to_string()))?;
        if c.format != 1 {
            return Err(BenchError::Format("format must be 1".into()));
        }
        for (id, e) in &c.scenario {
            if let Some(bad) = e
                .metrics
                .keys()
                .find(|m| crate::tools::bench::metric::find(m).is_none())
            {
                return Err(BenchError::Format(format!("{id}: unknown metric {bad:?}")));
            }
        }
        Ok(c)
    }

    /// The class that `metric` of `scenario` may not exceed.
    #[must_use]
    pub fn expected(&self, scenario: &str, metric: &str) -> Option<Class> {
        let e = self.scenario.get(scenario)?;
        Some(e.metrics.get(metric).copied().unwrap_or(e.default))
    }

    /// The margins that apply to `scenario`.
    #[must_use]
    pub fn margins(&self, scenario: &str) -> Margins {
        self.scenario
            .get(scenario)
            .and_then(|e| e.margins)
            .unwrap_or(self.margins)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "format = 1\n[margins]\ncounter = 2.0\nallocation = 25.0\ntime = 50.0\nmemory = 50.0\n\
        [scenario.\"a:b\"]\ndefault = \"linear\"\ntick-median-ms = \"constant\"\n";

    #[test]
    fn a_metric_overrides_the_default() {
        let c = Curves::parse(TEXT).unwrap();
        assert_eq!(c.expected("a:b", "allocs"), Some(Class::Linear));
        assert_eq!(c.expected("a:b", "tick-median-ms"), Some(Class::Constant));
        assert_eq!(c.expected("x:y", "allocs"), None);
        assert!((c.margins("a:b").of(Kind::Counter) - 2.0).abs() < f64::EPSILON);
    }

    #[test]
    fn an_unknown_metric_is_refused() {
        let text = TEXT.replace("tick-median-ms", "tick-mean-ms");
        assert!(Curves::parse(&text).is_err());
    }
}
