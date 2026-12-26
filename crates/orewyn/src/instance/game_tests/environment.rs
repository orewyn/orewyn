//! The test environments of the data packs, as vanilla's `TestEnvironmentDefinition`
//! ([ADR-0449](../../../../../docs/adr/ADR-0449-test-environments-hold-for-one-run.md)).

use serde_json::Value;

use orewyn_shared::world::game_rules::{GameRule, RuleValue};

use super::Folder;
use crate::model::{Difficulty, TestCondition, TestWeather};

/// How deep environments may name one another, so that a circle ends.
const MAX_NESTING: usize = 8;
/// The most environments that one test's environment takes in all, so that ones that name
/// many others do not multiply at each level.
const MAX_EXPANSIONS: usize = 256;

fn rule((id, value): (&String, &Value)) -> Option<TestCondition> {
    let rule = GameRule::from_id(id)?;
    let value = RuleValue::parse(rule, &value.to_string()).ok()?;
    Some(TestCondition::Rule(rule, value))
}

fn weather(name: &str) -> Option<TestWeather> {
    match name {
        "clear" => Some(TestWeather::Clear),
        "rain" => Some(TestWeather::Rain),
        "thunder" => Some(TestWeather::Thunder),
        _ => None,
    }
}

fn difficulty(name: &str) -> Option<Difficulty> {
    match name {
        "peaceful" => Some(Difficulty::Peaceful),
        "easy" => Some(Difficulty::Easy),
        "normal" => Some(Difficulty::Normal),
        "hard" => Some(Difficulty::Hard),
        _ => None,
    }
}

impl Folder {
    /// What `environment`, an ID or written out, sets. `None` if it is missing or wrong.
    /// The types `function` and `timelines` set nothing, as orewyn runs no data pack
    /// functions and timelines.
    pub(super) fn conditions(&self, environment: &Value) -> Option<Vec<TestCondition>> {
        let mut left = MAX_EXPANSIONS;
        self.expand(environment, MAX_NESTING, &mut left)
    }

    /// [`Self::conditions`], with what is left of the depth and of the environments.
    fn expand(
        &self,
        environment: &Value,
        depth: usize,
        left: &mut usize,
    ) -> Option<Vec<TestCondition>> {
        let depth = depth.checked_sub(1)?;
        *left = left.checked_sub(1)?;
        if let Some(id) = environment.as_str() {
            return match self.json(id, "test_environment") {
                Some(text) => {
                    let json = serde_json::from_str::<Value>(&text.ok()?).ok()?;
                    json.is_object()
                        .then(|| self.expand(&json, depth, left))
                        .flatten()
                }
                // Built in, and sets nothing.
                None => matches!(id, "minecraft:default" | "default").then(Vec::new),
            };
        }
        let kind = environment["type"].as_str()?;
        Some(match kind.strip_prefix("minecraft:").unwrap_or(kind) {
            "all_of" => {
                let mut all = Vec::new();
                for part in environment["definitions"].as_array()? {
                    all.extend(self.expand(part, depth, left)?);
                }
                all
            }
            "game_rules" => {
                let rules = environment["rules"].as_object()?;
                rules.iter().map(rule).collect::<Option<_>>()?
            }
            "clock_time" => match environment["clock"].as_str()? {
                "minecraft:overworld" => {
                    vec![TestCondition::Time(environment["time"].as_u64()?)]
                }
                // `ponytail:` the clock of the End is not set.
                _ => Vec::new(),
            },
            "weather" => vec![TestCondition::Weather(weather(
                environment["weather"].as_str()?,
            )?)],
            "difficulty" => vec![TestCondition::Difficulty(difficulty(
                environment["difficulty"].as_str()?,
            )?)],
            "function" | "timelines" => {
                tracing::warn!("a test environment of type `{kind}` sets nothing yet");
                Vec::new()
            }
            _ => return None,
        })
    }
}
