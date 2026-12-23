//! The land itself: a floating island in layers, with a terraced mountain behind the
//! buildings, water, woods and a path to the summit. Computed column by column.

mod flora;
mod path;
mod rock;
mod shape;
mod water;

use super::brush::at;
use super::canvas::Canvas;
use crate::layout::{DECK, RADIUS};

const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// The y of the highest block of a column once the path has cut into it.
fn surface(x: i32, z: i32) -> i32 {
    let top = shape::top(x, z);
    path::level(x, z).map_or(top, |(y, _)| y.min(top))
}

/// One column of rock and what covers it. Only the blocks that can be seen are written: a
/// call has 20 ms, and nobody digs here.
// ponytail: the island is hollow; fill it if the lobby ever lets players dig.
fn column(canvas: &mut Canvas<'_>, x: i32, z: i32, inland: i32) {
    let top = shape::top(x, z);
    let bottom = shape::bottom(x, z, inland);
    let deck = x * x + z * z <= RADIUS * RADIUS;
    // How far down the ground beside this column drops, and the span that open air sees: from
    // the lowest neighbouring surface to the top, and from the bottom to the highest
    // neighbouring underside.
    let (mut drop, mut upper, mut lower) = (0, top - 2, bottom + 1);
    for (dx, dz) in SIDES {
        let beside = shape::inland(x + dx, z + dz);
        if beside > 0 {
            drop = drop.max(top - shape::top(x + dx, z + dz));
            upper = upper.min(surface(x + dx, z + dz) - 1);
            lower = lower.max(shape::bottom(x + dx, z + dz, beside) + 1);
        } else {
            (upper, lower) = (bottom, top);
        }
    }
    upper = upper.min(surface(x, z) - 2);
    for y in (bottom..top).filter(|y| *y >= upper || *y <= lower) {
        // Soil under gentle ground, rock everywhere else.
        let soil = !deck && drop < 3 && y >= top - 2 && top < DECK + 36;
        let block = if soil {
            "minecraft:dirt"
        } else {
            rock::stratum(x, y, z)
        };
        canvas.set(x, y, z, block);
    }
    let (surface, grows) = rock::cover(x, top, z, drop);
    canvas.set(x, top, z, surface);
    if !deck && !water::wet(x, z) {
        if let Some(plant) = rock::plant(x, z).filter(|_| grows) {
            canvas.set(x, top + 1, z, plant);
        } else if surface == "minecraft:snow_block" && drop < 2 {
            canvas.set(x, top + 1, z, "minecraft:snow[layers=2]");
        }
    }
    hanging(canvas, at(x, bottom - 1, z));
}

/// Roots, vines of chain and lanterns under the island.
fn hanging(canvas: &mut Canvas<'_>, under: orewyn::satchel::geom::BlockPos) {
    use super::brush::{CHAIN, HANGING, hash};
    let (x, y, z) = (under.x, under.y, under.z);
    match hash(x, 3, z) % 41 {
        0 => {
            let length = 2 + i32::try_from(hash(x, 8, z) % 6).unwrap_or(0);
            for down in 0..length {
                canvas.set(x, y - down, z, CHAIN);
            }
            canvas.set(x, y - length, z, HANGING);
        }
        1..=5 => canvas.set(x, y, z, "minecraft:hanging_roots[waterlogged=false]"),
        _ => {}
    }
}

/// Draws the land of the canvas's chunk.
pub fn paint(canvas: &mut Canvas<'_>) {
    let (x0, z0) = canvas.origin();
    for x in x0..x0 + 16 {
        for z in z0..z0 + 16 {
            let inland = shape::inland(x, z);
            if inland > 0 {
                column(canvas, x, z, inland);
            }
            water::paint(canvas, x, z, inland > 0);
        }
    }
    flora::paint(canvas);
    for x in x0..x0 + 16 {
        for z in z0..z0 + 16 {
            if let Some(level) = path::level(x, z) {
                path::paint(canvas, x, z, shape::top(x, z), level);
            }
        }
    }
}
