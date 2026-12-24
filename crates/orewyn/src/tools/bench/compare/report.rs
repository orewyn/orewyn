//! The samples of both sides, their medians and ratios.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use serde::Serialize;

use super::Options;
use crate::tools::bench::error::BenchError;

/// Which server a sample is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// The vanilla Java server.
    Vanilla,
    /// orewyn.
    Orewyn,
}

/// Metrics that count work done and are not compared.
const COUNTS: [&str; 2] = ["view-chunks", "flight-chunks"];

/// The samples of one metric.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Row {
    /// One value for each round of vanilla.
    pub vanilla: Vec<f64>,
    /// One value for each round of orewyn.
    pub orewyn: Vec<f64>,
}

impl Row {
    /// The lowest and highest ratio of a single round.
    #[must_use]
    pub fn range(&self) -> Option<(f64, f64)> {
        let pairs = self.vanilla.iter().zip(&self.orewyn);
        let ratios = pairs.filter(|(_, l)| **l > 0.0).map(|(v, l)| v / l);
        ratios.fold(None, |seen, r| {
            let (low, high) = seen.unwrap_or((r, r));
            Some((low.min(r), high.max(r)))
        })
    }

    /// Vanilla's median divided by orewyn's: above 1 orewyn is better, because
    /// every compared metric is a cost.
    #[must_use]
    pub fn ratio(&self) -> Option<f64> {
        let (v, l) = (median(&self.vanilla)?, median(&self.orewyn)?);
        (l > 0.0).then(|| v / l)
    }
}

fn median(values: &[f64]) -> Option<f64> {
    let mut v = values.to_vec();
    v.sort_by(f64::total_cmp);
    let mid = v.len() / 2;
    match v.len() {
        0 => None,
        n if n % 2 == 1 => v.get(mid).copied(),
        _ => Some(f64::midpoint(*v.get(mid - 1)?, *v.get(mid)?)),
    }
}

/// Everything a comparison measured.
#[derive(Debug, Clone, Serialize)]
pub struct Comparison {
    /// The view distance.
    pub view_distance: u32,
    /// Players who joined the made world.
    pub players: u32,
    /// The JVM heap limit.
    pub heap: String,
    /// The cores of the server under test, if pinned.
    pub server_cores: Option<String>,
    /// The samples by metric.
    pub rows: BTreeMap<String, Row>,
}

impl Comparison {
    /// An empty comparison.
    #[must_use]
    pub fn new(options: &Options) -> Self {
        Self {
            view_distance: options.view_distance,
            players: options.players,
            heap: options.heap.clone(),
            server_cores: options.cores.as_ref().map(|c| c.0.clone()),
            rows: BTreeMap::new(),
        }
    }

    /// Adds one sample.
    pub(crate) fn add(&mut self, side: Side, metric: &str, value: f64) {
        let row = self.rows.entry(metric.to_owned()).or_default();
        match side {
            Side::Vanilla => row.vanilla.push(value),
            Side::Orewyn => row.orewyn.push(value),
        }
    }

    /// The metrics that are compared, with their ratios.
    pub fn ratios(&self) -> impl Iterator<Item = (&str, f64)> {
        self.rows
            .iter()
            .filter(|(m, _)| !COUNTS.contains(&m.as_str()))
            .filter_map(|(m, r)| Some((m.as_str(), r.ratio()?)))
    }

    /// A Markdown table of the medians.
    #[must_use]
    pub fn table(&self) -> String {
        let mut out = String::from(
            "| Metric | Vanilla | orewyn | Vanilla / orewyn | Rounds |\n|---|---|---|---|---|\n",
        );
        for (metric, row) in &self.rows {
            let number = |v: &[f64]| median(v).map_or_else(|| "-".into(), |m| format!("{m:.3}"));
            let compared = !COUNTS.contains(&metric.as_str());
            let ratio = row
                .ratio()
                .filter(|_| compared)
                .map_or_else(|| "-".into(), |r| format!("{r:.2}"));
            let range = row
                .range()
                .filter(|_| compared)
                .map_or_else(|| "-".into(), |(l, h)| format!("{l:.2} to {h:.2}"));
            let _ = writeln!(
                out,
                "| {metric} | {} | {} | {ratio} | {range} |",
                number(&row.vanilla),
                number(&row.orewyn)
            );
        }
        out
    }

    /// Writes every sample as JSON.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be written.
    pub fn write_json(&self, path: &Path) -> Result<(), BenchError> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text =
            serde_json::to_string_pretty(self).map_err(|e| BenchError::Instance(e.to_string()))?;
        Ok(std::fs::write(path, text)?)
    }
}
