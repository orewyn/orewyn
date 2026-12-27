//! `RuleTest`, as ore targets use it.

use crate::vanilla::worldgen::math::java;
use serde_json::Value;

use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::blockset::parse_state;
use crate::vanilla::worldgen::features::provider::bad;
use crate::vanilla::worldgen::features::region::Region;
use crate::vanilla::worldgen::features::registry::{State, StateRegistry};
use crate::vanilla::worldgen::random::RandomSource;

/// A `RuleTest`, as ore targets use it.
#[derive(Clone, Debug)]
pub enum RuleTest {
    /// Always true.
    AlwaysTrue,
    /// `block_match`.
    Block(State),
    /// `blockstate_match`.
    State(State),
    /// `tag_match`.
    Tag(String),
    /// `random_block_match`.
    RandomBlock(State, f32),
    /// `random_blockstate_match`.
    RandomState(State, f32),
    /// `height_match`.
    Height(i32, i32),
    /// `all_of`.
    AllOf(Vec<RuleTest>),
    /// `any_of`.
    AnyOf(Vec<RuleTest>),
    /// `not`.
    Not(Box<RuleTest>),
}

impl RuleTest {
    /// Reads a rule test (`predicate_type`).
    ///
    /// # Errors
    /// For an unknown type.
    pub fn parse(registry: &StateRegistry, v: &Value) -> Result<Self, DataError> {
        let ty = v["predicate_type"].as_str().unwrap_or_default();
        let ty = ty.strip_prefix("minecraft:").unwrap_or(ty);
        let list = || -> Result<Vec<Self>, DataError> {
            v["rules"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|r| Self::parse(registry, r))
                .collect()
        };
        let block = |key: &str| parse_state(registry, &v[key]);
        let prob = || java::d2f(v["probability"].as_f64().unwrap_or(0.0));
        Ok(match ty {
            "always_true" => Self::AlwaysTrue,
            "block_match" => Self::Block(block("block")?),
            "blockstate_match" => Self::State(block("block_state")?),
            "tag_match" => Self::Tag(
                v["tag"]
                    .as_str()
                    .unwrap_or_default()
                    .trim_start_matches('#')
                    .to_owned(),
            ),
            "random_block_match" => Self::RandomBlock(block("block")?, prob()),
            "random_blockstate_match" => Self::RandomState(block("block_state")?, prob()),
            "height_match" => Self::Height(
                java::l2i(v["min_inclusive"].as_i64().unwrap_or(0)),
                java::l2i(v["max_inclusive"].as_i64().unwrap_or(0)),
            ),
            "all_of" => Self::AllOf(list()?),
            "any_of" => Self::AnyOf(list()?),
            "not" => Self::Not(Box::new(Self::parse(registry, &v["rule"])?)),
            other => return Err(bad(format!("rule test {other}"))),
        })
    }

    /// `test(state, pos, random)`.
    pub fn test<R: RandomSource>(
        &self,
        region: &Region,
        state: State,
        y: i32,
        random: &mut R,
    ) -> bool {
        let reg = &region.shared.registry;
        match self {
            Self::AlwaysTrue => true,
            Self::Block(b) => reg.block_index(state) == reg.block_index(*b),
            Self::State(s) => state == *s,
            Self::Tag(tag) => region.shared.blocks.contains(tag, reg.name(state)),
            Self::RandomBlock(b, p) => {
                reg.block_index(state) == reg.block_index(*b) && random.next_float() < *p
            }
            Self::RandomState(s, p) => state == *s && random.next_float() < *p,
            Self::Height(min, max) => *min <= y && y <= *max,
            Self::AllOf(rs) => rs.iter().all(|r| r.test(region, state, y, random)),
            Self::AnyOf(rs) => rs.iter().any(|r| r.test(region, state, y, random)),
            Self::Not(r) => !r.test(region, state, y, random),
        }
    }
}
