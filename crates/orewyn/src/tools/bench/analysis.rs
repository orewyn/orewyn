//! From the runs of a scenario to its curves.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::tools::bench::curve::{Class, Classified, Fit, classify, fit, unit_cost};
use crate::tools::bench::metric::{Kind, METRICS, Metric};
use crate::tools::bench::runner::RunResult;
use crate::tools::bench::scenario::Scenario;

/// Below this the marginal cost of a metric is noise, not growth.
#[must_use]
pub const fn noise_floor(m: &Metric) -> f64 {
    match m.kind {
        Kind::Time => 0.02,
        Kind::Memory => 512.0,
        Kind::Counter | Kind::Allocation => 0.0,
    }
}

/// The total rise (over the largest size) below which a rise of a unit cost is noise.
/// The gate's windows are short, so identical runs differ by this much
/// ([ADR-0051](../../../docs/adr/ADR-0051-the-bench-gate-in-the-commit-checks.md)).
#[must_use]
pub fn rise_floor(m: &Metric) -> f64 {
    match (m.kind, m.name) {
        (Kind::Time, _) => 0.05,
        (Kind::Memory, _) => 4096.0,
        (Kind::Counter, _) => 0.0,
        (Kind::Allocation, "allocs") => 2_000.0,
        (Kind::Allocation, _) => 262_144.0,
    }
}

/// The curve of one metric.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Curve {
    /// The metric.
    pub metric: String,
    /// The unit of the metric.
    pub unit: String,
    /// The fit over the median of the repeats; `None` when the cost stays
    /// below the noise floor (the curve is then constant).
    pub fit: Option<Fit>,
    /// The class of the median fit.
    pub class: Class,
    /// Whether the exponent is between the bands.
    pub unclear: bool,
    /// The class of the fit of each repeat.
    pub repeat_classes: Vec<Class>,
    /// Marginal cost for each unit of the stressor, in the metric's unit.
    pub unit_cost: f64,
    /// `(size in units, marginal cost)`.
    pub points: Vec<(f64, f64)>,
}

impl Curve {
    /// How many repeats classed this curve above `expected`.
    #[must_use]
    pub fn votes_above(&self, expected: Class) -> usize {
        self.repeat_classes
            .iter()
            .filter(|c| **c > expected)
            .count()
    }

    /// Whether most repeats class the curve above `expected` ("two of three").
    #[must_use]
    pub fn above(&self, expected: Class) -> bool {
        self.votes_above(expected) * 2 > self.repeat_classes.len()
    }
}

/// The curves of a scenario.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Analysis {
    /// The scenario ID.
    pub scenario: String,
    /// What one unit is.
    pub unit: String,
    /// One curve for each metric.
    pub curves: Vec<Curve>,
    /// The hash of the schedule of each size.
    pub schedule_hashes: BTreeMap<u64, u64>,
    /// Reasons of invalid runs, with the size.
    pub invalid: Vec<(u64, String)>,
    /// Packets that failed the codec check.
    pub codec_failures: Vec<String>,
    /// The smallest size at which the status queue was full, if any.
    pub queue_full_at: Option<u64>,
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

/// `runs[size][repeat]`, with size 0 as the idle instance.
pub type Runs = BTreeMap<u64, Vec<RunResult>>;

fn value(r: &RunResult, metric: &str, divisor: f64) -> f64 {
    let v = r.metrics.get(metric).copied().unwrap_or(0.0);
    match crate::tools::bench::metric::find(metric) {
        Some(m) if matches!(m.kind, Kind::Counter | Kind::Allocation) => v / divisor,
        _ => v,
    }
}

/// The marginal costs of `metric` for repeat `rep` (or the median of the
/// repeats with `None`), as `(units, cost)`.
fn points(runs: &Runs, metric: &str, rep: Option<usize>, scale: (f64, f64)) -> Vec<(f64, f64)> {
    let (per_size, divisor) = scale;
    let pick = |rs: &[RunResult]| match rep {
        Some(i) => rs.get(i).map_or(0.0, |r| value(r, metric, divisor)),
        None => median(rs.iter().map(|r| value(r, metric, divisor)).collect()),
    };
    // The idle instance is the median of its repeats in every fit: one noisy
    // idle run would otherwise move the whole curve of its repeat.
    let idle = runs.get(&0).map_or(0.0, |r| {
        median(r.iter().map(|r| value(r, metric, divisor)).collect())
    });
    runs.iter()
        .filter(|(size, _)| **size > 0)
        .map(|(size, rs)| (*size as f64 * per_size, pick(rs) - idle))
        .collect()
}

fn classify_points(pts: &[(f64, f64)], floor: f64) -> (Option<Fit>, Classified) {
    let above: Vec<(f64, f64)> = pts.iter().copied().filter(|(_, y)| *y > floor).collect();
    match fit(&above).filter(|_| above.len() >= 3.min(pts.len())) {
        Some(f) => (Some(f), classify(f.exponent)),
        None => (
            None,
            Classified {
                class: Class::Constant,
                unclear: false,
            },
        ),
    }
}

/// Fits the curves of every metric from the runs of a scenario.
#[must_use]
pub fn analyse(scenario: &Scenario, runs: &Runs) -> Analysis {
    let per_size = scenario.units_per_size as f64;
    let divisor = if scenario.per_tick {
        f64::from(scenario.total_ticks().max(1))
    } else {
        1.0
    };
    let scale = (per_size, divisor);
    let repeats = runs.values().map(Vec::len).max().unwrap_or(0);
    let curves = METRICS
        .iter()
        .map(|m| {
            let pts = points(runs, m.name, None, scale);
            let (fit, class) = classify_points(&pts, noise_floor(m));
            let repeat_classes = (0..repeats)
                .map(|i| {
                    classify_points(&points(runs, m.name, Some(i), scale), noise_floor(m))
                        .1
                        .lenient()
                })
                .collect();
            Curve {
                metric: m.name.to_owned(),
                unit: m.unit.to_owned(),
                fit,
                class: class.class,
                unclear: class.unclear,
                repeat_classes,
                unit_cost: unit_cost(&pts),
                points: pts,
            }
        })
        .collect();
    let all = runs.values().flatten();
    Analysis {
        scenario: scenario.id.clone(),
        unit: scenario.unit.clone(),
        curves,
        schedule_hashes: runs
            .iter()
            .filter_map(|(s, rs)| rs.first().map(|r| (*s, r.schedule_hash)))
            .collect(),
        invalid: all
            .clone()
            .filter_map(|r| r.invalid.clone().map(|why| (r.size, why)))
            .collect(),
        queue_full_at: runs
            .iter()
            .find(|(_, rs)| rs.iter().any(|r| r.queue_full > 0))
            .map(|(s, _)| *s),
        codec_failures: all.flat_map(|r| r.codec_failures.clone()).collect(),
    }
}
