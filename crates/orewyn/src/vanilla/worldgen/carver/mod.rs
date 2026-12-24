//! Carvers: caves and canyons, as 26.4.1 runs them.
//!
//! A carver writes into a [`CarvingMask`] before the terrain is filled; the fill step
//! reads the mask and lets the aquifer decide what a carved block becomes. The mask
//! for one chunk comes from the carvers of the 17 by 17 chunks around it.

mod canyon;
mod cave;
mod ellipsoid;
mod mask;
mod providers;

#[cfg(test)]
mod tests;

use crate::vanilla::worldgen::math::java;
pub use canyon::CanyonCarver;
pub use cave::CaveCarver;
pub use ellipsoid::{ChunkPos, can_reach, carve_ellipsoid};
pub use mask::{CarverOutput, CarvingMask};
pub use providers::{FloatProvider, HeightProvider, IntProvider, VerticalAnchor};

use serde_json::Value;

use crate::vanilla::worldgen::data::{DataError, WorldgenData};
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};
use crate::vanilla::worldgen::state::Anchors;

/// A `WorldCarver`.
#[derive(Clone, Debug)]
pub enum Carver {
    /// `minecraft:cave`, also used for the Nether's caves.
    Cave(CaveCarver),
    /// `minecraft:canyon`.
    Canyon(CanyonCarver),
}

impl Carver {
    /// The carver `id` of `worldgen/carver`.
    ///
    /// # Errors
    /// When the file is missing, malformed or of another type.
    pub fn load(data: &WorldgenData, id: &str) -> Result<Self, DataError> {
        Self::parse(&*data.read("carver", id)?)
    }

    /// Reads a carver from its JSON.
    ///
    /// # Errors
    /// When the type is unknown or a field is malformed.
    pub fn parse(json: &Value) -> Result<Self, DataError> {
        let ty = json.get("type").and_then(Value::as_str).unwrap_or_default();
        match ty.strip_prefix("minecraft:").unwrap_or(ty) {
            "cave" => CaveCarver::parse(json).map(Self::Cave),
            "canyon" => CanyonCarver::parse(json).map(Self::Canyon),
            other => Err(DataError::invalid(format!("unknown carver type {other}"))),
        }
    }

    /// `isStartChunk(random)`.
    pub fn is_start_chunk<R: RandomSource>(&self, random: &mut R) -> bool {
        let probability = match self {
            Self::Cave(c) => c.probability,
            Self::Canyon(c) => c.probability,
        };
        random.next_float() <= probability
    }

    /// `carve(...)`: what a carver that starts in `source` removes from `chunk`.
    pub fn carve<R: RandomSource>(
        &self,
        context: Anchors,
        random: &mut R,
        chunk: ChunkPos,
        source: ChunkPos,
        output: &mut dyn CarverOutput,
    ) {
        match self {
            Self::Cave(c) => c.carve(context, random, chunk, source, output),
            Self::Canyon(c) => c.carve(context, random, chunk, source, output),
        }
    }
}

/// `WorldgenRandom.setLargeFeatureSeed`.
pub fn set_large_feature_seed(random: &mut LegacyRandom, seed: i64, chunk_x: i32, chunk_z: i32) {
    random.set_seed(seed);
    let x_scale = random.next_long();
    let z_scale = random.next_long();
    let result =
        i64::from(chunk_x).wrapping_mul(x_scale) ^ i64::from(chunk_z).wrapping_mul(z_scale) ^ seed;
    random.set_seed(result);
}

/// `generateCarvingMask`: the blocks that the carvers of the chunks within 8 chunks remove from `chunk`.
///
/// `carvers_of` gives the carvers of the biome at a source chunk, in the order the biome
/// lists them (vanilla looks the biome up at the quart position of the chunk's lowest
/// corner, at Y 0). `min_y` and `max_y` are the generated height range of the chunk.
/// `protected_top` is 7 for a chunk generated now and 0 for one that is being upgraded.
pub fn generate_carving_mask<'a, C: IntoIterator<Item = &'a Carver>>(
    seed: i64,
    chunk: ChunkPos,
    context: Anchors,
    (min_y, max_y): (i32, i32),
    protected_top: i32,
    mut carvers_of: impl FnMut(ChunkPos) -> C,
) -> Option<CarvingMask> {
    let mask_min = context.min_y.max(min_y) + 1;
    let mask_max = (context.min_y + context.height - 1).min(max_y) - protected_top;
    let mut mask = CarvingMask::new(mask_min, mask_max);
    let mut random = LegacyRandom::new(0);
    for dx in -8..=8 {
        for dz in -8..=8 {
            let source = ChunkPos {
                x: chunk.x + dx,
                z: chunk.z + dz,
            };
            for (index, carver) in carvers_of(source).into_iter().enumerate() {
                set_large_feature_seed(
                    &mut random,
                    seed.wrapping_add(i64::from(java::count(index))),
                    source.x,
                    source.z,
                );
                if carver.is_start_chunk(&mut random) {
                    carver.carve(context, &mut random, chunk, source, &mut mask);
                }
            }
        }
    }
    (!mask.is_empty()).then_some(mask)
}
