//! The ten obsidian spikes of the central island, as `EndSpikeFeature` computes them.
//!
//! The `end_spike` feature places them; the dragon fight (milestone 0.3.6) needs the same list to
//! reset their crystals.

use crate::vanilla::worldgen::math::java;
use std::f64::consts::PI;

use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

/// The distance of each spike from the origin, in blocks.
const DISTANCE: f64 = 42.0;

/// `EndSpikeFeature.EndSpike`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EndSpike {
    /// The block X of the axis.
    pub center_x: i32,
    /// The block Z of the axis.
    pub center_z: i32,
    /// The radius of the obsidian column.
    pub radius: i32,
    /// The Y of the first block above the column.
    pub height: i32,
    /// Whether an iron bars cage surrounds the crystal.
    pub guarded: bool,
}

impl EndSpike {
    /// `isCenterWithinChunk`: whether the axis is in the chunk of the block `(x, z)`.
    #[must_use]
    pub fn is_center_within_chunk(&self, x: i32, z: i32) -> bool {
        x >> 4 == self.center_x >> 4 && z >> 4 == self.center_z >> 4
    }

    /// The spike at `index` of the circle, with the size of `rank`.
    fn at(index: i32, rank: i32) -> Self {
        // The same expression as Java's, so that `floor` sees the same rounding.
        let angle = 2.0 * (-PI + std::f64::consts::FRAC_PI_2 / 5.0 * f64::from(index));
        Self {
            center_x: java::d2i((DISTANCE * angle.cos()).floor()),
            center_z: java::d2i((DISTANCE * angle.sin()).floor()),
            radius: 2 + rank / 3,
            height: 76 + rank * 3,
            guarded: rank == 1 || rank == 2,
        }
    }
}

/// `EndSpikeFeature.getSpikesForLevel`: the spikes of a world seed, in vanilla's order (around
/// the circle).
#[must_use]
pub fn spikes(seed: i64) -> [EndSpike; 10] {
    let key = LegacyRandom::new(seed).next_long() & 0xFFFF;
    let mut ranks: [i32; 10] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9];
    LegacyRandom::new(key).shuffle(&mut ranks);
    std::array::from_fn(|i| EndSpike::at(java::count(i), ranks[i]))
}
