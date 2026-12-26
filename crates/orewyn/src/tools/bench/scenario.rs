//! Scenarios: one stressor, run at several sizes.

use serde::{Deserialize, Serialize};

use crate::tools::bench::error::BenchError;
use crate::tools::bench::expr::Expr;

mod console;

pub use console::Console;

/// The format version of scenario files.
pub const FORMAT: u32 = 1;

/// A number or an expression of `size`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Count {
    /// A fixed number.
    Num(u64),
    /// An expression of `size`.
    Text(String),
}

impl Count {
    /// Parses the expression.
    ///
    /// # Errors
    ///
    /// Fails on a bad expression.
    pub fn expr(&self) -> Result<Expr, BenchError> {
        match self {
            Self::Num(n) => Ok(Expr::Num(*n)),
            Self::Text(t) => Expr::parse(t),
        }
    }

    /// The value for `size`; a bad expression counts as 0 (the loader has
    /// refused those).
    #[must_use]
    pub fn eval(&self, size: u64) -> u64 {
        self.expr().map_or(0, |e| e.eval(size))
    }
}

/// When the players of a group arrive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "pattern",
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum Arrival {
    /// All at tick 0.
    AtOnce,
    /// One after the other, spread evenly over a number of ticks.
    Ramp {
        /// The spread.
        over_ticks: u32,
    },
    /// Each at a seeded random tick of a window.
    SeededJitter {
        /// The window.
        window_ticks: u32,
    },
}

/// A group of players with one behaviour.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Group {
    /// How many players.
    pub count: Count,
    /// When they arrive.
    pub arrive: Arrival,
    /// The behaviour, by ID.
    pub behaviour: String,
    /// Overrides the burst of every `send` step.
    pub burst: Option<Count>,
}

/// A test plugin package, with one manifest for each copy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct PluginSpec {
    /// The cargo package of the plugin, such as `orewyn-test-behaviors`.
    pub package: String,
    /// The plugin ID; `{i}` becomes the index of the copy.
    pub id: String,
    /// How many copies, each with its own ID.
    #[serde(default = "one")]
    pub copies: Count,
    /// The plugin kind in the manifest: `extension`, `foundation` or both, as the manifest writes it.
    /// A plugin that provides an engine contract needs `foundation`.
    #[serde(default = "extension")]
    pub kind: String,
    /// The manifest after `id`, `version` and `kind`.
    #[serde(default)]
    pub manifest: String,
    /// Extra lines for the plugin's table in the config, such as `worlds = ["orewyn:world"]`.
    #[serde(default)]
    pub config: String,
}

fn extension() -> String {
    "extension".to_owned()
}

fn one() -> Count {
    Count::Num(1)
}

/// What the instance runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct InstanceSpec {
    /// The instance config.
    pub config: String,
    /// Whether the event inspector is on.
    #[serde(default)]
    pub inspector: bool,
    /// How many extra worlds, as a count of `size`.
    pub worlds: Option<Count>,
    /// More TOML for the instance config, as whole tables such as `[tick]`
    /// and `[regions]`. It comes after the worlds.
    pub extra: Option<String>,
    /// The chunks of a flat template `test:arena` that the runner writes and declares.
    pub template_chunks: Option<u64>,
    /// The plugins.
    #[serde(default)]
    pub plugins: Vec<PluginSpec>,
}

/// A stressor at several sizes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Scenario {
    /// The file format version.
    pub format: u32,
    /// The ID, such as `core:connections`.
    pub id: String,
    /// What is stressed, in a few words.
    pub stressor: String,
    /// What one unit of the stressor is, such as `player`.
    pub unit: String,
    /// The seed of every schedule.
    pub seed: u64,
    /// The sizes of a full run.
    pub sizes: Vec<u64>,
    /// The sizes of a gate run.
    pub gate_sizes: Vec<u64>,
    /// Whether size is a rate (units each tick). Counters are then divided
    /// by the ticks of the run, so that the unit cost is for one unit.
    #[serde(default)]
    pub per_tick: bool,
    /// Units of the stressor for each size (default 1).
    #[serde(default = "one_u64")]
    pub units_per_size: u64,
    /// Ticks before the measured window.
    pub warmup_ticks: u32,
    /// Ticks of the measured window.
    pub ticks: u32,
    /// Runs of each size; the median counts.
    pub repeats: u32,
    /// Warmup of a gate run, when shorter than a full run's.
    pub gate_warmup_ticks: Option<u32>,
    /// Measured ticks of a gate run, when shorter than a full run's.
    pub gate_ticks: Option<u32>,
    /// Repeats of a gate run, when fewer than a full run's.
    pub gate_repeats: Option<u32>,
    /// What the instance runs.
    pub instance: InstanceSpec,
    /// The groups of players.
    #[serde(default)]
    pub group: Vec<Group>,
    /// Commands typed while the players play, in order of `at`.
    #[serde(default)]
    pub console: Vec<Console>,
}

const fn one_u64() -> u64 {
    1
}

impl Scenario {
    /// Parses and checks a scenario file.
    ///
    /// # Errors
    ///
    /// Fails if the text is not a scenario of this format.
    pub fn parse(text: &str) -> Result<Self, BenchError> {
        let s: Self =
            toml::from_str(text).map_err(|e| BenchError::Format(format!("scenario: {e}")))?;
        s.check()?;
        Ok(s)
    }

    fn check(&self) -> Result<(), BenchError> {
        let bad = |why: &str| Err(BenchError::Format(format!("scenario {}: {why}", self.id)));
        if self.format != FORMAT {
            return bad("format must be 1");
        }
        if self.sizes.is_empty() || self.gate_sizes.is_empty() {
            return bad("sizes and gate-sizes need at least one size");
        }
        if self.ticks == 0 || self.repeats == 0 {
            return bad("ticks and repeats must be at least 1");
        }
        for g in &self.group {
            g.count.expr()?;
            if let Some(b) = &g.burst {
                b.expr()?;
            }
        }
        for c in &self.console {
            c.times.expr()?;
        }
        if !self.console.is_sorted_by_key(|c| c.at) {
            return bad("console commands must be in the order of `at`");
        }
        for p in &self.instance.plugins {
            p.copies.expr()?;
        }
        Ok(())
    }

    /// The scenario as a gate runs it: the gate sizes and the shorter runs.
    #[must_use]
    pub fn for_gate(&self) -> Self {
        let mut s = self.clone();
        s.sizes.clone_from(&self.gate_sizes);
        s.warmup_ticks = self.gate_warmup_ticks.unwrap_or(self.warmup_ticks);
        s.ticks = self.gate_ticks.unwrap_or(self.ticks);
        s.repeats = self.gate_repeats.unwrap_or(self.repeats);
        s
    }

    /// Ticks of one run: the warmup and the measured window.
    #[must_use]
    pub const fn total_ticks(&self) -> u32 {
        self.warmup_ticks.saturating_add(self.ticks)
    }
}

#[cfg(test)]
mod tests;
