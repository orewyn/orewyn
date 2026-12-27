//! Block predicates and rule tests.

use crate::vanilla::worldgen::math::java;
use serde_json::Value;

use super::blockset::{BlockSet, parse_state};
use super::heightmap::Heightmap;
use super::provider::{bad, type_of};
use super::region::Region;
use super::registry::{State, StateRegistry, flag};
use super::survive::can_survive;

mod dir;
mod rule_test;

use crate::vanilla::worldgen::carver::VerticalAnchor;
use crate::vanilla::worldgen::data::DataError;
pub use dir::Dir;
pub use rule_test::RuleTest;

fn offset(v: &Value) -> [i32; 3] {
    let at = |i: usize| {
        java::l2i(
            v.get("offset")
                .and_then(|o| o.get(i))
                .and_then(Value::as_i64)
                .unwrap_or(0),
        )
    };
    [at(0), at(1), at(2)]
}

fn corner(v: &Value, key: &str) -> Result<[i32; 3], DataError> {
    let at = |i: usize| v[key][i].as_i64().map(java::l2i).ok_or_else(|| bad(key));
    Ok([at(0)?, at(1)?, at(2)?])
}

/// A `BlockPredicate`.
#[derive(Clone, Debug)]
pub enum BlockPredicate {
    /// Always true.
    True,
    /// `matching_blocks`.
    Blocks([i32; 3], BlockSet),
    /// `matching_block_tag`.
    Tag([i32; 3], String),
    /// `matching_fluids`.
    Fluids([i32; 3], Vec<String>),
    /// `would_survive`.
    WouldSurvive([i32; 3], State),
    /// `solid`.
    Solid([i32; 3]),
    /// `replaceable`.
    Replaceable([i32; 3]),
    /// `has_sturdy_face`.
    SturdyFace([i32; 3], Dir),
    /// `inside_world_bounds`.
    InsideWorld([i32; 3]),
    /// `below_heightmap`.
    BelowHeightmap(Heightmap),
    /// `unobstructed`: always true during generation.
    Unobstructed,
    /// `not`.
    Not(Box<BlockPredicate>),
    /// `all_of`.
    AllOf(Vec<BlockPredicate>),
    /// `any_of`.
    AnyOf(Vec<BlockPredicate>),
    /// `volume_match`: every position of the box from the first corner to the second.
    Volume([i32; 3], [i32; 3], Box<BlockPredicate>),
    /// `height_range`.
    HeightRange(VerticalAnchor, VerticalAnchor),
}

impl BlockPredicate {
    /// Reads a predicate.
    ///
    /// # Errors
    /// For an unknown type or a malformed field.
    pub fn parse(registry: &StateRegistry, v: &Value) -> Result<Self, DataError> {
        let list = |key: &str| -> Result<Vec<Self>, DataError> {
            v[key]
                .as_array()
                .into_iter()
                .flatten()
                .map(|p| Self::parse(registry, p))
                .collect()
        };
        Ok(match type_of(v) {
            "true" => Self::True,
            "matching_blocks" => Self::Blocks(offset(v), BlockSet::parse(&v["blocks"])?),
            "matching_block_tag" => Self::Tag(
                offset(v),
                v["tag"]
                    .as_str()
                    .ok_or_else(|| bad("tag"))?
                    .trim_start_matches('#')
                    .to_owned(),
            ),
            "matching_fluids" => {
                let names = match &v["fluids"] {
                    Value::String(s) => vec![s.clone()],
                    other => other
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|s| s.as_str().map(str::to_owned))
                        .collect(),
                };
                Self::Fluids(offset(v), names)
            }
            "would_survive" => Self::WouldSurvive(offset(v), parse_state(registry, &v["state"])?),
            "solid" => Self::Solid(offset(v)),
            "replaceable" => Self::Replaceable(offset(v)),
            "has_sturdy_face" => Self::SturdyFace(
                offset(v),
                Dir::parse(v["direction"].as_str().unwrap_or_default())
                    .ok_or_else(|| bad("direction"))?,
            ),
            "inside_world_bounds" => Self::InsideWorld(offset(v)),
            "below_heightmap" => Self::BelowHeightmap(
                Heightmap::parse(v["heightmap"].as_str().unwrap_or_default())
                    .ok_or_else(|| bad("heightmap"))?,
            ),
            "unobstructed" => Self::Unobstructed,
            "not" => Self::Not(Box::new(Self::parse(registry, &v["predicate"])?)),
            "all_of" => Self::AllOf(list("predicates")?),
            "any_of" => Self::AnyOf(list("predicates")?),
            "volume_match" => Self::Volume(
                corner(v, "min")?,
                corner(v, "max")?,
                Box::new(Self::parse(registry, &v["match"])?),
            ),
            "height_range" => Self::HeightRange(
                VerticalAnchor::parse(&v["min_inclusive"])?,
                VerticalAnchor::parse(&v["max_inclusive"])?,
            ),
            other => return Err(bad(format!("block predicate {other}"))),
        })
    }

    /// `test(level, pos)`.
    pub fn test(&self, region: &mut Region, pos: [i32; 3]) -> bool {
        let at = |o: &[i32; 3]| [pos[0] + o[0], pos[1] + o[1], pos[2] + o[2]];
        match self {
            Self::True | Self::Unobstructed => true,
            Self::Blocks(o, set) => {
                let p = at(o);
                set.contains(&region.shared, region.get(p[0], p[1], p[2]))
            }
            Self::Tag(o, tag) => {
                let p = at(o);
                let state = region.get(p[0], p[1], p[2]);
                region
                    .shared
                    .blocks
                    .contains(tag, region.shared.registry.name(state))
            }
            Self::Fluids(o, names) => {
                let p = at(o);
                let state = region.get(p[0], p[1], p[2]);
                fluid_in(region, state, names)
            }
            Self::WouldSurvive(o, state) => {
                let p = at(o);
                can_survive(region, *state, p)
            }
            Self::Solid(o) => {
                let p = at(o);
                region.has(p[0], p[1], p[2], flag::SOLID)
            }
            Self::Replaceable(o) => {
                let p = at(o);
                region.has(p[0], p[1], p[2], flag::REPLACEABLE)
            }
            Self::SturdyFace(o, dir) => region.is_sturdy(at(o), *dir),
            Self::InsideWorld(o) => region.in_height(at(o)[1]),
            Self::BelowHeightmap(map) => pos[1] < region.height(*map, pos[0], pos[2]),
            Self::Not(p) => !p.test(region, pos),
            Self::AllOf(ps) => ps.iter().all(|p| p.test(region, pos)),
            Self::AnyOf(ps) => ps.iter().any(|p| p.test(region, pos)),
            Self::Volume(min, max, matching) => (min[0]..=max[0]).all(|x| {
                (min[2]..=max[2])
                    .all(|z| (min[1]..=max[1]).all(|y| matching.test(region, at(&[x, y, z]))))
            }),
            Self::HeightRange(a, b) => {
                let ctx = region.anchors();
                (a.resolve(ctx)..=b.resolve(ctx)).contains(&pos[1])
            }
        }
    }
}

/// The ID of the fluid of a state with `flags`, which its scheduled ticks name.
#[must_use]
pub fn fluid_name(flags: u64) -> Option<&'static str> {
    if flags & flag::FLUID == 0 {
        return None;
    }
    let source = flags & flag::FLUID_SOURCE != 0;
    Some(match (flags & flag::LAVA != 0, source) {
        (true, true) => "minecraft:lava",
        (true, false) => "minecraft:flowing_lava",
        (false, true) => "minecraft:water",
        (false, false) => "minecraft:flowing_water",
    })
}

/// Whether the fluid of a state is one of the named fluids.
fn fluid_in(region: &Region, state: State, names: &[String]) -> bool {
    let name = fluid_name(region.shared.registry.flags(state)).unwrap_or("minecraft:empty");
    names.iter().any(|n| {
        n == name
            || n.strip_prefix('#')
                .is_some_and(|t| region.shared.fluids.contains(t, name))
    })
}
