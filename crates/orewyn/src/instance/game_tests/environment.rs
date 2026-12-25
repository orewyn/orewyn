//! The test environments of the data packs, as vanilla's `TestEnvironmentDefinition`
//! ([ADR i1040](../../../../../docs/adr/i1040-test-environments-hold-for-one-run.md)).

use serde_json::Value;

use orewyn_shared::world::game_rules::{GameRule, RuleValue};

use super::{Folder, file, text};
use crate::model::{Difficulty, TestCondition, TestWeather};

/// How deep environments may name one another, so that a circle ends.
pub(super) const MAX_NESTING: usize = 8;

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
    pub(super) fn conditions(
        &self,
        environment: &Value,
        depth: usize,
    ) -> Option<Vec<TestCondition>> {
        let depth = depth.checked_sub(1)?;
        if let Some(id) = environment.as_str() {
            let found = self.packs().iter().rev().find_map(|data| {
                file(data, id, "test_environment", "json").filter(|path| path.is_file())
            });
            return match found {
                Some(path) => {
                    let json = serde_json::from_str::<Value>(&text(&path)?).ok()?;
                    json.is_object()
                        .then(|| self.conditions(&json, depth))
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
                    all.extend(self.conditions(part, depth)?);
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
