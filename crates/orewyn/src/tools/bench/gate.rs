//! The gate: what fails `cargo xtask bench --gate`
//! ([ADR-0051](../../../docs/adr/ADR-0051-the-bench-gate-in-the-commit-checks.md),
//! [ADR-0208](../../../docs/adr/ADR-0208-performance-does-not-block-merges.md)).

use std::collections::BTreeMap;
use std::fmt;

use crate::tools::bench::analysis::{Analysis, noise_floor, rise_floor};
use crate::tools::bench::curve::Class;
use crate::tools::bench::curves_file::Curves;
use crate::tools::bench::metric;

/// One reason for the gate to fail, or to say nothing.
#[derive(Debug, Clone, PartialEq)]
pub enum Finding {
    /// A curve in a class above its expected class.
    Curve {
        /// The scenario.
        scenario: String,
        /// The metric.
        metric: String,
        /// The growth exponent of the fit.
        exponent: f64,
        /// The class it fell in.
        class: Class,
        /// The class it may not exceed.
        expected: Class,
    },
    /// A unit cost over its margin.
    Rise {
        /// The scenario.
        scenario: String,
        /// The metric.
        metric: String,
        /// The unit cost in the baseline.
        baseline: f64,
        /// The unit cost now.
        now: f64,
        /// The margin, in percent.
        margin: f64,
    },
    /// A packet that did not decode or encode again to the same bytes.
    Codec {
        /// The scenario.
        scenario: String,
        /// The packet and the player.
        what: String,
    },
    /// A run in which the swarm was the bottleneck: no verdict.
    Invalid {
        /// The scenario.
        scenario: String,
        /// The size.
        size: u64,
        /// Why.
        why: String,
    },
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Curve {
                scenario,
                metric,
                exponent,
                class,
                expected,
            } => write!(
                f,
                "{scenario}: {metric} grows as {class} (exponent {exponent:.2}); it may not grow faster than {expected}"
            ),
            Self::Rise {
                scenario,
                metric,
                baseline,
                now,
                margin,
            } => write!(
                f,
                "{scenario}: unit cost of {metric} is {now:.4}, {:.1}% over the baseline {baseline:.4} (margin {margin}%)",
                (now / baseline - 1.0) * 100.0
            ),
            Self::Codec { scenario, what } => write!(f, "{scenario}: codec check failed: {what}"),
            Self::Invalid {
                scenario,
                size,
                why,
            } => {
                write!(f, "{scenario}: the run at size {size} is invalid: {why}")
            }
        }
    }
}

/// The outcome for one or more scenarios.
#[derive(Debug, Clone, Default)]
pub struct Verdict {
    /// Reasons to fail.
    pub failures: Vec<Finding>,
    /// Runs that cannot count either way.
    pub invalid: Vec<Finding>,
    /// Things to tell the developer, such as a missing baseline.
    pub notes: Vec<String>,
}

impl Verdict {
    /// Whether the gate passes: nothing failed and every run was valid.
    #[must_use]
    pub fn passes(&self) -> bool {
        self.failures.is_empty() && self.invalid.is_empty()
    }
}

/// Checks the analysis of a scenario against `bench/curves.toml` and, when
/// there is one, the baseline unit costs of the same scenario.
#[must_use]
pub fn evaluate(
    a: &Analysis,
    curves: &Curves,
    baseline: Option<&BTreeMap<String, f64>>,
) -> Verdict {
    let mut v = Verdict::default();
    let id = &a.scenario;
    for (size, why) in &a.invalid {
        v.invalid.push(Finding::Invalid {
            scenario: id.clone(),
            size: *size,
            why: why.clone(),
        });
    }
    for what in &a.codec_failures {
        v.failures.push(Finding::Codec {
            scenario: id.clone(),
            what: what.clone(),
        });
    }
    if !a.invalid.is_empty() {
        return v;
    }
    let margins = curves.margins(id);
    for c in &a.curves {
        let Some(m) = metric::find(&c.metric).filter(|m| m.gated) else {
            continue;
        };
        if let Some(expected) = curves.expected(id, &c.metric).filter(|e| c.above(*e)) {
            v.failures.push(Finding::Curve {
                scenario: id.clone(),
                metric: c.metric.clone(),
                exponent: c.fit.map_or(0.0, |f| f.exponent),
                class: c.class,
                expected,
            });
        }
        let largest = c.points.iter().map(|p| p.1).fold(0.0, f64::max);
        let rise = baseline
            .and_then(|b| b.get(&c.metric))
            .copied()
            .filter(|b| *b > 0.0);
        let top = c.points.iter().map(|p| p.0).fold(0.0, f64::max);
        let moved = (c.unit_cost - rise.unwrap_or(0.0)) * top;
        if let Some(base) =
            rise.filter(|_| m.rise_checked() && largest > noise_floor(m) && moved > rise_floor(m))
        {
            let margin = margins.of(m.kind);
            if c.unit_cost > base * (1.0 + margin / 100.0) {
                v.failures.push(Finding::Rise {
                    scenario: id.clone(),
                    metric: c.metric.clone(),
                    baseline: base,
                    now: c.unit_cost,
                    margin,
                });
            }
        }
    }
    v
}

#[cfg(test)]
mod tests;
