//! `MineshaftStructure` and `MineshaftPieces`: the shafts grown from a room, moved below the
//! sea (or, in the badlands, to the surface), and their blocks.

mod children;
mod piece;
mod post;
mod shapes;
mod support;

use std::collections::BTreeSet;
use std::rc::Rc;

use super::context::Context;
use super::geom::{BBox, Direction, Pos};
use super::heights::{FIRST_FREE, Surface, drop_below_sea};
use super::piece::StructurePiece;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

/// The sea level of the overworld, and its lowest block.
const SEA_LEVEL: i32 = 63;
const MIN_Y: i32 = -64;

#[derive(Clone, Copy, Debug)]
enum Kind {
    Room,
    Corridor {
        facing: Direction,
        rails: bool,
        spiders: bool,
    },
    Crossing {
        facing: Direction,
        two_floors: bool,
    },
    Stairs(Direction),
}

/// One piece of the layout, before the mineshaft moves to its height.
#[derive(Clone, Copy)]
struct Shaft {
    kind: Kind,
    bbox: BBox,
    depth: i32,
}

struct Builder {
    pieces: Vec<Shaft>,
    /// The parts of the room's walls that lead into a shaft.
    entrances: Vec<BBox>,
    /// The corner of the room, which limits how far the shafts go.
    origin: (i32, i32),
    random: LegacyRandom,
}

/// The room and all the shafts that grow from it.
fn grow(mut random: LegacyRandom, (cx, cz): (i32, i32)) -> Builder {
    random.next_double();
    let (west, north) = (cx * 16 + 2, cz * 16 + 2);
    let x = west + 7 + random.next_int_bounded(6);
    let y = 54 + random.next_int_bounded(6);
    let z = north + 7 + random.next_int_bounded(6);
    let room = Shaft {
        kind: Kind::Room,
        bbox: BBox {
            min: [west, 50, north],
            max: [x, y, z],
        },
        depth: 0,
    };
    let mut builder = Builder {
        pieces: vec![room],
        entrances: Vec::new(),
        origin: (west, north),
        random,
    };
    builder.children(room);
    builder
}

/// How far a badlands mineshaft moves: its centre goes to a height between the sea and the
/// surface. `None` where no such height has a biome of the structure.
fn mesa_drop(
    ctx: &Context<'_>,
    random: &mut LegacyRandom,
    all: BBox,
    (cx, cz): (i32, i32),
) -> Option<i32> {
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
        SEA_LEVEL + random.next_int_bounded(surface - SEA_LEVEL + 1)
    };
    Some(target - centre[1])
}

/// Where a mineshaft starts, and its pieces.
type Laid = (Pos, Vec<Rc<dyn StructurePiece>>);

/// The generation point of the mineshaft in chunk `(cx, cz)` and its pieces; `None` where a
/// badlands mineshaft has no biome at any height.
pub(super) fn layout(
    ctx: &Context<'_>,
    mesa: bool,
    random: LegacyRandom,
    (cx, cz): (i32, i32),
) -> Result<Option<Laid>, DataError> {
    let mut builder = grow(random, (cx, cz));
    let all = builder
        .pieces
        .iter()
        .map(|p| p.bbox)
        .reduce(BBox::union)
        .unwrap_or_else(|| builder.pieces[0].bbox);
    let dy = if mesa {
        let Some(dy) = mesa_drop(ctx, &mut builder.random, all, (cx, cz)) else {
            return Ok(None);
        };
        dy
    } else {
        drop_below_sea(&mut builder.random, all, (SEA_LEVEL, MIN_Y))
    };
    let blocking = Rc::new(ctx.library.biome_tag("minecraft:mineshaft_blocking")?);
    let pieces = build(&builder, dy, mesa, &blocking);
    Ok(Some(([cx * 16 + 8, 50 + dy, cz * 16], pieces)))
}

/// The pieces of a finished layout, moved by `dy`.
fn build(
    builder: &Builder,
    dy: i32,
    mesa: bool,
    blocking: &Rc<BTreeSet<String>>,
) -> Vec<Rc<dyn StructurePiece>> {
    let entrances: Vec<BBox> = builder
        .entrances
        .iter()
        .map(|b| b.moved([0, dy, 0]))
        .collect();
    let entrances: Rc<[BBox]> = entrances.into();
    builder
        .pieces
        .iter()
        .map(|p| -> Rc<dyn StructurePiece> {
            let bbox = p.bbox.moved([0, dy, 0]);
            let shaft = Shaft { bbox, ..*p };
            Rc::new(piece::Piece::new(
                shaft,
                mesa,
                Rc::clone(blocking),
                Rc::clone(&entrances),
            ))
        })
        .collect()
}
