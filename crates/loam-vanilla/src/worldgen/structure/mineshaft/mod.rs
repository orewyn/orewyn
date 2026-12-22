//! `MineshaftPieces`, without the blocks: the piece boxes, which decide how far the whole
//! mineshaft moves down, and so the biome it is tested in.

mod children;
mod shapes;

use super::context::Context;
use super::geom::{BBox, Direction, Pos};
use super::heights::{FIRST_FREE, Surface};
use crate::worldgen::random::{LegacyRandom, RandomSource};

/// The sea level of the overworld, and its lowest block.
const SEA_LEVEL: i32 = 63;
const MIN_Y: i32 = -64;

#[derive(Clone, Copy)]
enum Kind {
    Room,
    Corridor(Direction),
    Crossing { facing: Direction, two_floors: bool },
    Stairs(Direction),
}

struct Builder {
    pieces: Vec<BBox>,
    /// The corner of the room, which limits how far the shafts go.
    origin: (i32, i32),
    random: LegacyRandom,
}

/// The generation point of the mineshaft in chunk `(cx, cz)`, and its piece boxes; `None`
/// where a badlands mineshaft, which hangs from the surface, has no biome at any height.
pub(super) fn layout(
    ctx: &Context<'_>,
    mesa: bool,
    mut random: LegacyRandom,
    (cx, cz): (i32, i32),
) -> Option<(Pos, Vec<BBox>)> {
    random.next_double();
    let (west, north) = (cx * 16 + 2, cz * 16 + 2);
    let x = west + 7 + random.next_int_bounded(6);
    let y = 54 + random.next_int_bounded(6);
    let z = north + 7 + random.next_int_bounded(6);
    let room = BBox {
        min: [west, 50, north],
        max: [x, y, z],
    };
    let mut builder = Builder {
        pieces: vec![room],
        origin: (west, north),
        random,
    };
    builder.children(Kind::Room, room, 0);
    let all = builder.pieces.iter().copied().fold(room, BBox::union);
    let dy = if mesa {
        let centre = [0, 1, 2].map(|a| all.min[a] + (all.max[a] - all.min[a] + 1) / 2);
        // The point ends at 50 plus the move, which is from sea level to the top surface.
        let rise = 50 - centre[1];
        let reach = (SEA_LEVEL + rise, SEA_LEVEL.max(FIRST_FREE.1) + rise);
        if !ctx.may_allow(cx * 16 + 8, cz * 16, reach) {
            return None;
        }
        let surface = ctx
            .heights
            .first_free(ctx.terrain, centre[0], centre[2], Surface::World);
        let target = if surface <= SEA_LEVEL {
            SEA_LEVEL
        } else {
            SEA_LEVEL + builder.random.next_int_bounded(surface - SEA_LEVEL + 1)
        };
        target - centre[1]
    } else {
        let max = SEA_LEVEL - 10;
        let mut top = all.y_span() + MIN_Y + 1;
        if top < max {
            top += builder.random.next_int_bounded(max - top);
        }
        top - all.max[1]
    };
    let boxes = builder.pieces.iter().map(|b| b.moved([0, dy, 0])).collect();
    Some(([cx * 16 + 8, 50 + dy, cz * 16], boxes))
}
