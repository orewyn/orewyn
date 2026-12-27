//! The feature types that the Nether biomes list and the overworld does not.

mod blobs;
mod columns;
mod delta;
mod fungus;
mod patchy_square;
mod pillar;
mod spread;

use serde_json::Value;

use super::Ctx;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::blockset::parse_state;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::predicate::BlockPredicate;
use crate::vanilla::worldgen::features::provider::{IntProvider, bad};
use crate::vanilla::worldgen::features::registry::State;

/// A feature type of the Nether biomes.
pub enum Nether {
    /// `netherrack_replace_blobs`.
    Blobs(blobs::Blobs),
    /// `delta_feature`.
    Delta(delta::Delta),
    /// `random_neighbor_spread`.
    Spread(spread::Spread),
    /// `single_block_pillar`.
    Pillar(pillar::Pillar),
    /// `projected_random_patchy_square`.
    PatchySquare(patchy_square::PatchySquare),
    /// `stepped_column_cluster`.
    Columns(columns::Columns),
    /// `huge_fungus`.
    Fungus(fungus::Fungus),
}

impl Nether {
    /// Reads the config of a type, or `None` for a type that is not one of these.
    pub(super) fn parse(lib: &Library, ty: &str, v: &Value) -> Result<Option<Self>, DataError> {
        Ok(Some(match ty {
            "netherrack_replace_blobs" => Self::Blobs(blobs::Blobs::parse(lib, v)?),
            "delta_feature" => Self::Delta(delta::Delta::parse(lib, v)?),
            "random_neighbor_spread" => Self::Spread(spread::Spread::parse(lib, v)?),
            "single_block_pillar" => Self::Pillar(pillar::Pillar::parse(lib, v)?),
            "projected_random_patchy_square" => {
                Self::PatchySquare(patchy_square::PatchySquare::parse(lib, v)?)
            }
            "stepped_column_cluster" => Self::Columns(columns::Columns::parse(lib, v)?),
            "huge_fungus" => Self::Fungus(fungus::Fungus::parse(lib, v)?),
            _ => return Ok(None),
        }))
    }

    pub(super) fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        match self {
            Self::Blobs(f) => f.place(ctx, origin),
            Self::Delta(f) => f.place(ctx, origin),
            Self::Spread(f) => f.place(ctx, origin),
            Self::Pillar(f) => f.place(ctx, origin),
            Self::PatchySquare(f) => f.place(ctx, origin),
            Self::Columns(f) => f.place(ctx, origin),
            Self::Fungus(f) => f.place(ctx, origin),
        }
    }
}

/// The int provider of a key of a config.
fn int(v: &Value, key: &str) -> Result<IntProvider, DataError> {
    IntProvider::parse(v.get(key).ok_or_else(|| bad(key))?)
}

/// The block state of a key of a config.
fn state(lib: &Library, v: &Value, key: &str) -> Result<State, DataError> {
    parse_state(&lib.shared.registry, &v[key])
}

/// The block predicate of a key of a config.
fn predicate(lib: &Library, v: &Value, key: &str) -> Result<BlockPredicate, DataError> {
    BlockPredicate::parse(&lib.shared.registry, &v[key])
}
