//! `Heightmap.primeHeightmaps` and `Heightmap.update`.

use super::{HEIGHT, MIN_Y, Shared, index};
use crate::features::heightmap::Heightmap;
use crate::features::registry::State;

/// `Heightmap.primeHeightmaps` for one type: the first Y above the top counting block.
pub(super) fn prime(shared: &Shared, states: &[State], map: Heightmap) -> Vec<i16> {
    let mut out = vec![0i16; 256];
    for z in 0..16 {
        for x in 0..16 {
            let mut top = 0;
            for y in (MIN_Y..MIN_Y + HEIGHT).rev() {
                let s = states[index(x, y, z)];
                if shared.heights.opaque(map, s) {
                    top = y + 1 - MIN_Y;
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
    map: Heightmap,
    x: i32,
    y: i32,
    z: i32,
    state: State,
) {
    let slot = (z * 16 + x) as usize;
    let first_available = i32::from(heights[slot]) + MIN_Y;
    if y <= first_available - 2 {
        return;
    }
    if shared.heights.opaque(map, state) {
        if y >= first_available {
            heights[slot] = (y + 1 - MIN_Y) as i16;
        }
    } else if first_available - 1 == y {
        let mut found = MIN_Y;
        for below in (MIN_Y..y).rev() {
            if shared.heights.opaque(map, states[index(x, below, z)]) {
                found = below + 1;
                break;
            }
        }
        heights[slot] = (found - MIN_Y) as i16;
    }
}
