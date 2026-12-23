//! The room under the blue terracotta: the pressure plate on the TNT, and the four chests.

use super::super::super::coded::Painter;

const AIR: &str = "air";
const CUT: &str = "cut_sandstone";
const CHISELED: &str = "chiseled_sandstone";

pub(super) fn shaft(p: &mut Painter<'_, '_>) {
    p.fill([8, -14, 8], [12, -11, 12], CUT);
    p.fill([8, -10, 8], [12, -10, 12], CHISELED);
    p.fill([8, -9, 8], [12, -9, 12], CUT);
    p.fill([8, -8, 8], [12, -1, 12], "sandstone");
    p.fill([9, -11, 9], [11, -1, 11], AIR);
    p.set([10, -11, 10], "stone_pressure_plate");
    p.hollow([9, -13, 9], [11, -13, 11], "tnt", AIR);
}

/// The niche of each chest: its opening, the stone behind it and the chest itself.
pub(super) fn chests(p: &mut Painter<'_, '_>) {
    // West, east, north and south, as the offsets from the middle.
    for [dx, dz] in [[-1, 0], [1, 0], [0, -1], [0, 1]] {
        let at = |far: i32, y: i32| [10 + dx * far, y, 10 + dz * far];
        p.set(at(2, -11), AIR);
        p.set(at(2, -10), AIR);
        p.set(at(3, -10), CHISELED);
        p.set(at(3, -11), CUT);
    }
    // `Direction.Plane.HORIZONTAL`: north, east, south and west.
    for [dx, dz] in [[0, -1], [1, 0], [0, 1], [-1, 0]] {
        p.chest(
            [10 + dx * 2, -11, 10 + dz * 2],
            "minecraft:chests/desert_pyramid",
        );
    }
}
