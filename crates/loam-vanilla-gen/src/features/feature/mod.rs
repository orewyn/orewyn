//! Configured features: the type, its parsed config and `place`.

mod chorus;
#[cfg(test)]
mod chorus_island_tests;
mod column;
mod end_gateway;
mod end_island;
mod end_platform;
mod end_spike;
#[cfg(test)]
mod end_spike_tests;
mod nether;
mod ore;
mod select;
mod simple;
mod spring;

use serde_json::Value;

use super::library::Library;
use super::provider::{bad, type_of};
use super::region::Region;
use crate::data::DataError;
use crate::random::WorldgenRandom;

/// What a feature places with: the region, the random source and the library.
pub struct Ctx<'a> {
    /// The blocks.
    pub region: &'a mut Region,
    /// The decoration random source.
    pub random: &'a mut WorldgenRandom,
    /// The data.
    pub lib: &'a Library,
}

/// A `ConfiguredFeature`.
pub enum Feature {
    /// `ore`.
    Ore(ore::Ore),
    /// `scattered_ore`.
    ScatteredOre(ore::Ore),
    /// `simple_block`.
    SimpleBlock(simple::SimpleBlock),
    /// `random_selector`, `simple_random_selector`, `random_boolean_selector`, `sequence`,
    /// `overlay`.
    Select(select::Select),
    /// `block_column`.
    Column(column::Column),
    /// `spring_feature`.
    Spring(spring::Spring),
    /// The types of the Nether biomes.
    Nether(Box<nether::Nether>),
    /// `chorus_plant`.
    ChorusPlant,
    /// `end_island`.
    EndIsland,
    /// `end_gateway`.
    EndGateway,
    /// `end_spike`.
    EndSpike(end_spike::EndSpike),
    /// `end_platform`.
    EndPlatform(end_platform::EndPlatform),
    /// A type that is not implemented yet: it places nothing.
    Unsupported(String),
}

impl Feature {
    /// Reads a configured feature.
    ///
    /// # Errors
    /// For a malformed config.
    pub fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        let ty = type_of(v);
        Ok(match ty {
            "ore" => Self::Ore(ore::Ore::parse(lib, v)?),
            "scattered_ore" => Self::ScatteredOre(ore::Ore::parse(lib, v)?),
            "simple_block" => Self::SimpleBlock(simple::SimpleBlock::parse(lib, v)?),
            "random_selector"
            | "weighted_random_selector"
            | "simple_random_selector"
            | "random_boolean_selector"
            | "sequence"
            | "overlay" => Self::Select(select::Select::parse(lib, ty, v)?),
            "block_column" => Self::Column(column::Column::parse(lib, v)?),
            "spring_feature" => Self::Spring(spring::Spring::parse(lib, v)?),
            "chorus_plant" => Self::ChorusPlant,
            "end_island" => Self::EndIsland,
            "end_gateway" => Self::EndGateway,
            "end_spike" => Self::EndSpike(end_spike::EndSpike::parse(lib, v)?),
            "end_platform" => Self::EndPlatform(end_platform::EndPlatform::parse(lib)?),
            "" => return Err(bad("feature without a type")),
            other => {
                if let Some(nether) = nether::Nether::parse(lib, other, v)? {
                    return Ok(Self::Nether(Box::new(nether)));
                }
                lib.note_unsupported(other);
                Self::Unsupported(other.to_owned())
            }
        })
    }

    /// `place(level, generator, random, origin)`.
    pub fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        match self {
            Self::Ore(o) => o.place(ctx, origin),
            Self::ScatteredOre(o) => o.place_scattered(ctx, origin),
            Self::SimpleBlock(s) => s.place(ctx, origin),
            Self::Select(s) => s.place(ctx, origin),
            Self::Column(f) => f.place(ctx, origin),
            Self::Spring(f) => f.place(ctx, origin),
            Self::Nether(f) => f.place(ctx, origin),
            Self::ChorusPlant => chorus::place(ctx, origin),
            Self::EndIsland => end_island::place(ctx, origin),
            Self::EndGateway => end_gateway::place(ctx, origin),
            Self::EndSpike(s) => s.place(ctx, origin),
            Self::EndPlatform(p) => p.place(ctx, origin),
            Self::Unsupported(_) => false,
        }
    }
}
