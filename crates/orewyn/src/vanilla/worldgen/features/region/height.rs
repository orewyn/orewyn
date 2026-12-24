//! `Heightmap.primeHeightmaps` and `Heightmap.update`.

use crate::vanilla::worldgen::math::java;
use std::sync::Arc;

use orewyn_shared::world::Dimension;

use super::{Region, Shared, index};
use crate::vanilla::worldgen::features::heightmap::Heightmap;
use crate::vanilla::worldgen::features::registry::State;

/// `Heightmap.primeHeightmaps` for one type: the first Y above the top counting block.
pub(super) fn prime(
    shared: &Shared,
    states: &[State],
    extent: Dimension,
    map: Heightmap,
) -> Vec<i16> {
    let min_y = extent.min_y;
    let mut out = vec![0i16; 256];
    for z in 0..16 {
        for x in 0..16 {
            let mut top = 0;
            for y in (min_y..min_y + extent.height).rev() {
                let s = states[index(min_y, x, y, z)];
                if shared.heights.opaque(map, s) {
                    top = y + 1 - min_y;
                    break;
                }
            }
            out[java::index(z * 16 + x)] = java::i2s(top);
        }
    }
    out
}

/// `Heightmap.update`.
#[allow(clippy::too_many_arguments, reason = "mirrors Heightmap.update")]
pub(super) fn update_height(
    heights: &mut [i16],
    shared: &Shared,
    states: &[State],
    extent: Dimension,
    map: Heightmap,
    x: i32,
    y: i32,
    z: i32,
    state: State,
) {
    let min_y = extent.min_y;
    let slot = java::index(z * 16 + x);
    let first_available = i32::from(heights[slot]) + min_y;
    if y <= first_available - 2 {
        return;
    }
    if shared.heights.opaque(map, state) {
        if y >= first_available {
            heights[slot] = java::i2s(y + 1 - min_y);
        }
    } else if first_available - 1 == y {
        let mut found = min_y;
        for below in (min_y..y).rev() {
            if shared
                .heights
                .opaque(map, states[index(min_y, x, below, z)])
            {
                found = below + 1;
                break;
            }
        }
        heights[slot] = java::i2s(found - min_y);
    }
}

impl Region {
    /// `getHeight(type, x, z)`: the Y of the first block above the highest that counts, as
    /// `WorldGenRegion.getHeight` returns it (one more than the highest taken block).
    pub fn height(&mut self, map: Heightmap, x: i32, z: i32) -> i32 {
        let shared = Arc::clone(&self.shared);
        let extent = self.extent;
        let Some(chunk) = self.chunks.get_mut(&(x >> 4, z >> 4)) else {
            return extent.min_y;
        };
        if chunk.heightmaps[map.index()].is_none() {
            chunk.heightmaps[map.index()] = Some(prime(&shared, &chunk.states, extent, map));
        }
        let h = chunk.heightmaps[map.index()]
            .as_ref()
            .map_or(0, |h| h[java::index((z & 15) * 16 + (x & 15))]);
        i32::from(h) + extent.min_y
    }
}
