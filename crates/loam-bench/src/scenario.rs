//! Scenarios: one stressor, run at several sizes.

use serde::{Deserialize, Serialize};

use crate::error::BenchError;
use crate::expr::Expr;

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

/// A test or example plugin package, with one manifest for each copy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct PluginSpec {
    /// The cargo package of the plugin, such as `loam-test-behaviors`.
    pub package: String,
    /// The plugin ID; `{i}` becomes the index of the copy.
    pub id: String,
    /// How many copies, each with its own ID.
    #[serde(default = "one")]
    pub copies: Count,
    /// The manifest after `id`, `version` and `kind`.
    #[serde(default)]
    pub manifest: String,
    /// Extra lines for the plugin's table in the config, such as `scope = "world"`.
    #[serde(default)]
    pub config: String,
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
    /// Units of the stressor for each size (default 1).
    #[serde(default = "one_u64")]
    pub units_per_size: u64,
    /// Ticks before the measured window.
    pub warmup_ticks: u32,
    /// Ticks of the measured window.
    pub ticks: u32,
    /// Runs of each size; the median counts.
    pub repeats: u32,
    /// What the instance runs.
    pub instance: InstanceSpec,
    /// The groups of players.
    #[serde(default)]
    pub group: Vec<Group>,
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
        for p in &self.instance.plugins {
            p.copies.expr()?;
        }
        Ok(())
    }

    /// Ticks of one run: the warmup and the measured window.
    #[must_use]
    pub const fn total_ticks(&self) -> u32 {
        self.warmup_ticks.saturating_add(self.ticks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) const CONNECTIONS: &str = r#"
format = 1
id = "core:connections"
stressor = "players"
unit = "player"
seed = 1
sizes = [16, 32]
gate-sizes = [8, 16]
warmup-ticks = 10
ticks = 40
repeats = 3

[instance]
config = "bench/instances/void.toml"
plugins = []

[[group]]
count = "size"
arrive = { pattern = "ramp", over-ticks = 4 }
behaviour = "idle"
"#;

    #[test]
    fn parses_a_scenario() {
        let s = Scenario::parse(CONNECTIONS).unwrap();
        assert_eq!(s.group[0].count.eval(16), 16);
        assert_eq!(s.total_ticks(), 50);
    }

    #[test]
    fn refuses_a_bad_expression_and_an_unknown_key() {
        assert!(Scenario::parse(&CONNECTIONS.replace("\"size\"", "\"size / 2\"")).is_err());
        assert!(Scenario::parse(&CONNECTIONS.replace("seed = 1", "seed = 1\nspeed = 2")).is_err());
        assert!(Scenario::parse(&CONNECTIONS.replace("format = 1", "format = 2")).is_err());
    }

    #[test]
    fn round_trips_through_the_parser() {
        let s = Scenario::parse(CONNECTIONS).unwrap();
        assert_eq!(s, Scenario::parse(&toml::to_string(&s).unwrap()).unwrap());
    }
}
