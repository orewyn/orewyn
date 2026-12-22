//! `Heightmap.primeHeightmaps` and `Heightmap.update`.

use loam_world::Dimension;

use super::{Shared, index};
use crate::features::heightmap::Heightmap;
use crate::features::registry::State;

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
            out[(z * 16 + x) as usize] = top as i16;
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
    let slot = (z * 16 + x) as usize;
    let first_available = i32::from(heights[slot]) + min_y;
    if y <= first_available - 2 {
        return;
    }
    if shared.heights.opaque(map, state) {
        if y >= first_available {
            heights[slot] = (y + 1 - min_y) as i16;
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
        heights[slot] = (found - min_y) as i16;
    }
}
