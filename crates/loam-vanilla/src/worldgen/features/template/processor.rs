//! The structure processors the feature templates use.

use serde_json::Value;

use crate::worldgen::data::DataError;
use crate::worldgen::features::blockset::{BlockSet, parse_state};
use crate::worldgen::features::feature::Ctx;
use crate::worldgen::features::library::Library;
use crate::worldgen::features::predicate::RuleTest;
use crate::worldgen::features::provider::{bad, type_of};
use crate::worldgen::features::registry::State;
use crate::worldgen::random::{LegacyRandom, RandomSource};

/// One rule of a `rule` processor.
pub(in crate::worldgen::features) struct Rule {
    input: RuleTest,
    location: RuleTest,
    output: State,
}

/// A `StructureProcessor`.
pub(in crate::worldgen::features) enum Processor {
    /// `block_rot`: keeps each block (of `blocks`, or all) with a chance of `integrity`.
    Rot {
        integrity: f32,
        blocks: Option<BlockSet>,
    },
    /// `protected_blocks`: does not replace these world blocks.
    Protected(BlockSet),
    /// `rule`: replaces a block when both tests pass.
    Rules(Vec<Rule>),
}

impl Processor {
    /// Reads a processor list: its name or an inline object.
    ///
    /// # Errors
    /// When the data is missing or holds an unknown processor.
    pub(in crate::worldgen::features) fn list(
        lib: &Library,
        v: &Value,
    ) -> Result<Vec<Self>, DataError> {
        let named;
        let list = match v {
            Value::String(name) => {
                named = lib.data().read("processor_list", name)?;
                &named
            }
            _ => v,
        };
        list["processors"]
            .as_array()
            .ok_or_else(|| bad("processors"))?
            .iter()
            .map(|p| Self::parse(lib, p))
            .collect()
    }

    fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        let registry = &lib.shared.registry;
        let ty = v["processor_type"].as_str().unwrap_or_else(|| type_of(v));
        Ok(match ty.strip_prefix("minecraft:").unwrap_or(ty) {
            "block_rot" => Self::Rot {
                integrity: v["integrity"].as_f64().ok_or_else(|| bad("integrity"))? as f32,
                blocks: v.get("rottable_blocks").map(BlockSet::parse).transpose()?,
            },
            "protected_blocks" => Self::Protected(BlockSet::parse(&v["value"])?),
            "rule" => {
                let mut rules = Vec::new();
                for rule in v["rules"].as_array().into_iter().flatten() {
                    rules.push(Rule {
                        input: RuleTest::parse(registry, &rule["input_predicate"])?,
                        location: RuleTest::parse(registry, &rule["location_predicate"])?,
                        output: parse_state(registry, &rule["output_state"])?,
                    });
                }
                Self::Rules(rules)
            }
            other => return Err(bad(format!("structure processor {other}"))),
        })
    }

    /// `processBlock`: the state to place at the world position `pos`, or `None` to skip it.
    pub(super) fn process(&self, ctx: &mut Ctx, pos: [i32; 3], state: State) -> Option<State> {
        let [x, y, z] = pos;
        match self {
            Self::Rot { integrity, blocks } => {
                let affected = blocks
                    .as_ref()
                    .is_none_or(|b| b.contains(&ctx.region.shared, state));
                (!affected || ctx.random.next_float() <= *integrity).then_some(state)
            }
            Self::Protected(cannot) => {
                let found = ctx.region.get(x, y, z);
                (!cannot.contains(&ctx.region.shared, found)).then_some(state)
            }
            Self::Rules(rules) => {
                let mut random = LegacyRandom::new(position_seed(pos));
                let rule = rules.iter().find(|rule| {
                    let found = ctx.region.get(x, y, z);
                    rule.input.test(ctx.region, state, y, &mut random)
                        && rule.location.test(ctx.region, found, y, &mut random)
                });
                Some(rule.map_or(state, |r| r.output))
            }
        }
    }
}

/// `Mth.getSeed(x, y, z)`.
fn position_seed([x, y, z]: [i32; 3]) -> i64 {
    let seed = i64::from(x.wrapping_mul(3_129_871))
        ^ i64::from(z).wrapping_mul(116_129_781)
        ^ i64::from(y);
    let seed = seed
        .wrapping_mul(seed)
        .wrapping_mul(42_317_861)
        .wrapping_add(seed.wrapping_mul(11));
    seed >> 16
}

#[cfg(test)]
mod tests {
    use super::position_seed;

    #[test]
    fn position_seeds_follow_javas_int_and_long_arithmetic() {
        // Values printed by `Mth.getSeed` under Java 25.
        assert_eq!(position_seed([0, 0, 0]), 0);
        assert_eq!(position_seed([1, 2, 3]), -33_674_130_277_896);
        assert_eq!(position_seed([-5199, 40, -797]), -130_231_110_148_419);
    }
}
