//! `TheEndBiomeSource`: the End picks a biome from how far a position is from the middle and,
//! outside the middle, from the island density (the router's `erosion`).

use crate::density::Sampler;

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
}

impl EndBiomeSource {
    /// A source over the compiled `erosion` function of the End noise router.
    #[must_use]
    pub fn new(erosion: Sampler) -> Self {
        Self { erosion }
    }

    /// The biome at a quart position.
    #[must_use]
    pub fn biome(&self, qx: i32, qy: i32, qz: i32) -> &'static str {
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
