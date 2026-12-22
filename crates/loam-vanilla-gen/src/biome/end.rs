//! `TheEndBiomeSource`: the End picks a biome from how far a position is from the middle and,
//! outside the middle, from the island density (the router's `erosion`).

use std::sync::Arc;

use super::{BiomeContext, BiomeProvider};
use crate::data::DataError;
use crate::density::{Sampler, compile};
use crate::volume::Volume;

/// The biome of the main island.
pub const THE_END: &str = "minecraft:the_end";
/// The biome of the high parts of the outer islands.
pub const END_HIGHLANDS: &str = "minecraft:end_highlands";
/// The biome around the highlands.
pub const END_MIDLANDS: &str = "minecraft:end_midlands";
/// The biome of the sea of small islands.
pub const SMALL_END_ISLANDS: &str = "minecraft:small_end_islands";
/// The biome of the low edges.
pub const END_BARRENS: &str = "minecraft:end_barrens";

/// Every biome of the End, in the order vanilla lists them.
pub const END_BIOMES: [&str; 5] = [
    THE_END,
    END_HIGHLANDS,
    END_MIDLANDS,
    SMALL_END_ISLANDS,
    END_BARRENS,
];

/// The End biome source of one seed.
pub struct EndBiomeSource {
    erosion: Sampler,
    possible: Vec<String>,
}

impl EndBiomeSource {
    /// A source over the compiled `erosion` function of the End noise router.
    #[must_use]
    pub fn new(erosion: Sampler) -> Self {
        Self {
            erosion,
            possible: END_BIOMES.map(str::to_owned).to_vec(),
        }
    }

    /// The source of the noise settings of a [`BiomeContext`].
    ///
    /// # Errors
    /// When the `erosion` function is missing or malformed.
    pub fn load(context: &BiomeContext<'_>) -> Result<Self, DataError> {
        Ok(Self::new(compile(
            context.state,
            &context.router["erosion"],
        )?))
    }

    /// The name of the biome at a quart position.
    #[must_use]
    pub fn name(&self, qx: i32, qy: i32, qz: i32) -> &'static str {
        let (x, y, z) = (qx << 2, qy << 2, qz << 2);
        let (cx, cz) = (i64::from(x >> 4), i64::from(z >> 4));
        if cx * cx + cz * cz <= 4096 {
            return THE_END;
        }
        // The middle of the odd 16 block cell that the chunk is in.
        let at = |block: i32| ((block >> 4) * 2 + 1) * 8;
        let height = f64::from(self.erosion.sample_value(at(x), y, at(z)));
        if height > 0.25 {
            END_HIGHLANDS
        } else if height >= -0.0625 {
            END_MIDLANDS
        } else if height < -0.218_75 {
            SMALL_END_ISLANDS
        } else {
            END_BARRENS
        }
    }
}

impl BiomeProvider for EndBiomeSource {
    fn biome(&self, qx: i32, qy: i32, qz: i32) -> Arc<str> {
        Arc::from(self.name(qx, qy, qz))
    }

    fn grid(&self, volume: &Volume) -> Vec<Arc<str>> {
        // Vanilla asks the point path for every quart. A biome depends only on the chunk that
        // a quart is in (the `erosion` of the End has no Y), so each chunk is sampled once.
        let mut out = Vec::with_capacity(volume.size());
        let mut last: Option<((i32, i32), Arc<str>)> = None;
        for x in 0..volume.size_x {
            for z in 0..volume.size_z {
                let (bx, bz) = (volume.block_x(x), volume.block_z(z));
                let chunk = (bx >> 4, bz >> 4);
                let name = match &last {
                    Some((at, name)) if *at == chunk => Arc::clone(name),
                    _ => self.biome(bx >> 2, volume.min_y >> 2, bz >> 2),
                };
                last = Some((chunk, Arc::clone(&name)));
                out.extend((0..volume.size_y).map(|_| Arc::clone(&name)));
            }
        }
        out
    }

    fn possible(&self) -> &[String] {
        &self.possible
    }
}
