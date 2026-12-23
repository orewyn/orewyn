//! Block state providers.

use crate::worldgen::math::java;
use serde_json::Value;

mod get;

use super::blockset::parse_state;
use super::library::Library;
use super::predicate::{BlockPredicate, Dir};
use super::provider::{IntProvider, Weighted, bad, float, type_of};
use super::registry::State;
use crate::worldgen::data::DataError;
use crate::worldgen::noise::{Noise, NoiseStack};
use crate::worldgen::random::LegacyRandom;

/// A noise made from a seed and a parameters object.
pub struct SeededNoise {
    noise: NoiseStack,
}

impl SeededNoise {
    fn new(seed: i64, parameters: &Value) -> Result<Self, DataError> {
        let params = crate::worldgen::state::noise_parameters(parameters, "state provider")?;
        Ok(Self {
            noise: params.create(&mut LegacyRandom::new(seed)),
        })
    }

    fn get(&self, x: f64, y: f64, z: f64) -> f32 {
        self.noise.get3(x, y, z)
    }
}

/// A `BlockStateProvider`.
pub enum StateProvider {
    /// One state.
    Simple(State),
    /// `random_block`: the default state of one block of a set, each as likely.
    RandomBlock(Vec<State>),
    /// A weighted list of states.
    Weighted(Weighted<State>),
    /// `noise`.
    Noise {
        /// The noise.
        noise: SeededNoise,
        /// The scale.
        scale: f32,
        /// The states.
        states: Vec<State>,
    },
    /// `noise_threshold`.
    NoiseThreshold {
        /// The noise.
        noise: SeededNoise,
        /// The scale.
        scale: f32,
        /// The threshold.
        threshold: f32,
        /// The chance of the high states.
        high_chance: f32,
        /// The default state.
        default: State,
        /// States below the threshold.
        low: Vec<State>,
        /// States above the threshold.
        high: Vec<State>,
    },
    /// `dual_noise`.
    DualNoise {
        /// The noise.
        noise: SeededNoise,
        /// The scale.
        scale: f32,
        /// The slow noise.
        slow: SeededNoise,
        /// The slow scale.
        slow_scale: f32,
        /// The lowest and highest variety.
        variety: (i32, i32),
        /// The states.
        states: Vec<State>,
    },
    /// `rotated`.
    Rotated(Box<StateProvider>, Option<Dir>),
    /// `randomized_int`.
    RandomizedInt(Box<StateProvider>, String, IntProvider),
    /// `rule_based`.
    RuleBased(
        Option<Box<StateProvider>>,
        Vec<(BlockPredicate, StateProvider)>,
    ),
}

fn states(lib: &Library, v: &Value) -> Result<Vec<State>, DataError> {
    v.as_array()
        .ok_or_else(|| bad("states"))?
        .iter()
        .map(|s| parse_state(&lib.shared.registry, s))
        .collect()
}

/// The default states of a `HolderSet<Block>`: a tag, one name or a list of names.
fn block_states(lib: &Library, v: &Value) -> Result<Vec<State>, DataError> {
    let names: Vec<&str> = match v {
        Value::String(s) => match s.strip_prefix('#') {
            Some(tag) => lib.shared.blocks.ordered(tag),
            None => vec![s],
        },
        _ => v
            .as_array()
            .ok_or_else(|| bad("blocks"))?
            .iter()
            .filter_map(Value::as_str)
            .collect(),
    };
    if names.is_empty() {
        return Err(bad("empty block set"));
    }
    names
        .iter()
        .map(|n| lib.shared.registry.default_state(n).ok_or_else(|| bad(*n)))
        .collect()
}

/// A string names a provider of the registry, and a block only where there is none:
/// `minecraft:mangrove_propagule` is both, and the provider draws its age.
fn named(lib: &Library, name: &str, v: &Value) -> Result<StateProvider, DataError> {
    match lib.state_provider_named(name) {
        Err(DataError::Read { .. }) if lib.shared.registry.default_state(name).is_some() => {
            Ok(StateProvider::Simple(parse_state(&lib.shared.registry, v)?))
        }
        named => named,
    }
}

impl StateProvider {
    /// Reads a provider: a state, a named provider or an object with a `type`.
    ///
    /// # Errors
    /// For an unknown type or a malformed field.
    pub fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        if let Value::String(name) = v {
            return named(lib, name, v);
        }
        if v.get("type").is_none() {
            return Ok(Self::Simple(parse_state(&lib.shared.registry, v)?));
        }
        let seed = || v["seed"].as_i64().ok_or_else(|| bad("seed"));
        Ok(match type_of(v) {
            "simple_state_provider" | "simple" => {
                Self::Simple(parse_state(&lib.shared.registry, &v["state"])?)
            }
            "random_block" => Self::RandomBlock(block_states(lib, &v["blocks"])?),
            "weighted_state_provider" | "weighted" => {
                let mut items = Vec::new();
                for e in v["entries"].as_array().into_iter().flatten() {
                    let weight = java::l2i(e["weight"].as_i64().unwrap_or(1));
                    items.push((parse_state(&lib.shared.registry, &e["data"])?, weight));
                }
                Self::Weighted(Weighted::new(items))
            }
            "noise_provider" | "noise" => Self::Noise {
                noise: SeededNoise::new(seed()?, &v["noise"])?,
                scale: float(v, "scale")?,
                states: states(lib, &v["states"])?,
            },
            "noise_threshold_provider" | "noise_threshold" => Self::NoiseThreshold {
                noise: SeededNoise::new(seed()?, &v["noise"])?,
                scale: float(v, "scale")?,
                threshold: float(v, "threshold")?,
                high_chance: float(v, "high_chance")?,
                default: parse_state(&lib.shared.registry, &v["default_state"])?,
                low: states(lib, &v["low_states"])?,
                high: states(lib, &v["high_states"])?,
            },
            "dual_noise_provider" | "dual_noise" => Self::DualNoise {
                noise: SeededNoise::new(seed()?, &v["noise"])?,
                scale: float(v, "scale")?,
                slow: SeededNoise::new(seed()?, &v["slow_noise"])?,
                slow_scale: float(v, "slow_scale")?,
                variety: (
                    java::l2i(
                        v["variety"]["min_inclusive"]
                            .as_i64()
                            .or_else(|| v["variety"][0].as_i64())
                            .unwrap_or(1),
                    ),
                    java::l2i(
                        v["variety"]["max_inclusive"]
                            .as_i64()
                            .or_else(|| v["variety"][1].as_i64())
                            .unwrap_or(1),
                    ),
                ),
                states: states(lib, &v["states"])?,
            },
            "rotated_block_provider" | "rotated" => Self::Rotated(
                Box::new(Self::parse(lib, &v["state"])?),
                v["direction"].as_str().and_then(Dir::parse),
            ),
            "randomized_int_state_provider" | "randomized_int" => Self::RandomizedInt(
                Box::new(Self::parse(lib, &v["source"])?),
                v["property"].as_str().unwrap_or_default().to_owned(),
                IntProvider::parse(&v["values"])?,
            ),
            "rule_based_state_provider" | "rule_based" => {
                let mut rules = Vec::new();
                for r in v["rules"].as_array().into_iter().flatten() {
                    rules.push((
                        BlockPredicate::parse(&lib.shared.registry, &r["if_true"])?,
                        Self::parse(lib, &r["then"])?,
                    ));
                }
                let fallback = match v.get("fallback") {
                    Some(f) => Some(Box::new(Self::parse(lib, f)?)),
                    None => None,
                };
                Self::RuleBased(fallback, rules)
            }
            other => return Err(bad(format!("state provider {other}"))),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Arc;

    use serde_json::json;

    use super::StateProvider;
    use crate::worldgen::data::WorldgenData;
    use crate::worldgen::features::library::Library;
    use crate::worldgen::features::region::Shared;

    #[test]
    fn a_name_that_is_a_block_and_a_provider_means_the_provider() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
        if !dir.exists() {
            eprintln!("data/vanilla/26.4.1 is missing: run `cargo xtask extract-data`");
            return;
        }
        let shared = Arc::new(Shared::load(&dir).unwrap());
        let lib = Library::new(shared, WorldgenData::new(&dir));
        let parse = |name: &str| StateProvider::parse(&lib, &json!(name)).unwrap();
        assert!(!matches!(
            parse("minecraft:mangrove_propagule"),
            StateProvider::Simple(_)
        ));
        assert!(matches!(parse("minecraft:stone"), StateProvider::Simple(_)));
    }
}
