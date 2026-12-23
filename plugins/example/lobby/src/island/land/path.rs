//! The switchback path from the north of the deck to the lookout on the summit.

use super::super::brush::{HANGING, at, mix};
use super::super::canvas::Canvas;
use crate::layout::DECK;

/// The corners of the path: x, height above the deck and z. They switch back up the south
/// face of the highest peak, each further north than the last, so no two legs cross. No leg
/// rises faster than one block for each block walked.
const LEGS: [[i32; 3]; 9] = [
    [0, 0, -33],
    [-30, 12, -42],
    [0, 24, -49],
    [-36, 36, -56],
    [-4, 48, -63],
    [-32, 57, -68],
    [-6, 64, -73],
    [-16, 68, -75],
    [-22, 68, -76],
];

/// The lookout at the end of the path.
const LOOKOUT: [i32; 3] = LEGS[8];

/// The height of the path at a column, if the path crosses it, and whether it is its edge.
pub fn level(x: i32, z: i32) -> Option<(i32, bool)> {
    let summit = (x - LOOKOUT[0]).pow(2) + (z - LOOKOUT[2]).pow(2);
    if summit <= 18 {
        return Some((DECK + LOOKOUT[1], summit > 10));
    }
    LEGS.windows(2)
        .filter_map(|leg| {
            let [[x0, y0, z0], [x1, y1, z1]] = [*leg.first()?, *leg.get(1)?];
            let (dx, dz) = (x1 - x0, z1 - z0);
            let length = dx * dx + dz * dz;
            let along = ((x - x0) * dx + (z - z0) * dz).clamp(0, length);
            // Squared distance from the leg, times the squared length of the leg.
            let (px, pz) = (
                (x - x0) * length - dx * along,
                (z - z0) * length - dz * along,
            );
            let off = i64::from(px).pow(2) + i64::from(pz).pow(2);
            // The squared distance in hundredths: at most three blocks.
            let far = off * 100 / i64::from(length).pow(2);
            (far <= 300).then(|| (far, DECK + y0 + (y1 - y0) * along / length))
        })
        .min()
        .map(|(far, y)| (y, far > 150))
}

/// Lays the path over a column whose ground ends at `top`: cuts into the rock, or bridges
/// the air.
pub fn paint(canvas: &mut Canvas<'_>, x: i32, z: i32, top: i32, (y, edge): (i32, bool)) {
    for above in y + 1..=top.max(y) + 3 {
        canvas.set(x, above, z, "minecraft:air");
    }
    let lookout = y == DECK + LOOKOUT[1];
    let floor = if top < y - 1 || lookout {
        "minecraft:spruce_planks"
    } else {
        mix(
            at(x, y, z),
            &[
                "minecraft:gravel",
                "minecraft:dirt_path",
                "minecraft:gravel",
            ],
        )
    };
    // A dirt path turns to dirt under nothing but air, and gravel would fall from a bridge.
    canvas.set(x, y, z, floor);
    canvas.set(x, y - 1, z, "minecraft:cobblestone");
    if edge && (x + z * 3).rem_euclid(9) == 0 {
        canvas.set(x, y + 1, z, "minecraft:spruce_fence");
        canvas.set(x, y + 2, z, "minecraft:spruce_fence");
        canvas.set(
            x,
            y + 3,
            z,
            "minecraft:spruce_slab[type=bottom,waterlogged=false]",
        );
    } else if edge && (x + z * 3).rem_euclid(9) == 1 {
        canvas.set(x, y + 1, z, HANGING);
    }
}
