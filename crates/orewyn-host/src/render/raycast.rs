//! Draws a view: one ray for each pixel, walked block by block until it ends on one.
// ponytail: every block is a full cube of one colour, lit by its face only; take block shapes
// from the collision data and the chunk's light when pictures must look closer to the client.

use std::sync::Arc;

use orewyn_shared::world::images::View;
use orewyn_shared::world::{Chunk, ChunkPos};

use super::camera::{Camera, Vector};
use super::colour::{Paint, Paints};

/// What shows where no block is.
const SKY: [u8; 3] = [150, 190, 245];
/// The share of 256 that each face keeps of its colour.
const TOP: u16 = 256;
const BOTTOM: u16 = 128;
const EAST_WEST: u16 = 156;
const NORTH_SOUTH: u16 = 205;

/// The chunks of a view, found by position without a search.
struct Grid<'a> {
    low: (i32, i32),
    width: usize,
    chunks: Vec<Option<&'a Chunk>>,
}

impl<'a> Grid<'a> {
    fn new(chunks: &'a [Arc<Chunk>]) -> Self {
        let range = |f: fn(ChunkPos) -> i32| {
            let all = chunks.iter().map(move |c| f(c.pos));
            (all.clone().min().unwrap_or(0), all.max().unwrap_or(0))
        };
        let (x, z) = (range(|p| p.x), range(|p| p.z));
        let side = |(low, high): (i32, i32)| usize::try_from(high - low + 1).unwrap_or(0);
        let mut grid = Self {
            low: (x.0, z.0),
            width: side(x),
            chunks: vec![None; side(x) * side(z)],
        };
        for chunk in chunks {
            if let Some(slot) = grid
                .index(chunk.pos.x, chunk.pos.z)
                .and_then(|i| grid.chunks.get_mut(i))
            {
                *slot = Some(chunk);
            }
        }
        grid
    }

    fn index(&self, x: i32, z: i32) -> Option<usize> {
        let x = usize::try_from(x - self.low.0).ok()?;
        let z = usize::try_from(z - self.low.1).ok()?;
        (x < self.width).then(|| z * self.width + x)
    }

    fn block(&self, [x, y, z]: [i32; 3]) -> Option<u32> {
        let at = self.index(x >> 4, z >> 4)?;
        (*self.chunks.get(at)?)?.block(x, y, z)
    }
}

fn shade(colour: [u8; 3], by: u16) -> [u8; 3] {
    colour.map(|c| u8::try_from(u16::from(c) * by / 256).unwrap_or(u8::MAX))
}

/// `over` of 256 of `top` on `under`.
fn blend(under: [u8; 3], top: [u8; 3], over: u16) -> [u8; 3] {
    let mix = |under: u8, top: u8| {
        let mixed = u32::from(under) * u32::from(256 - over) + u32::from(top) * u32::from(over);
        u8::try_from(mixed >> 8).unwrap_or(u8::MAX)
    };
    let ([r, g, b], [tr, tg, tb]) = (under, top);
    [mix(r, tr), mix(g, tg), mix(b, tb)]
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "a ray stays within its distance of a camera inside the world border"
)]
fn cell_of(at: Vector) -> [i32; 3] {
    at.map(|v| v.floor() as i32)
}

/// How far along the ray the first block boundary is, for each axis.
#[expect(
    clippy::indexing_slicing,
    reason = "every index is an axis, 0 to 2, of an array of 3"
)]
fn first_boundaries(cell: [i32; 3], from: Vector, towards: Vector, apart: Vector) -> Vector {
    std::array::from_fn(|i| {
        let into = from[i] - f64::from(cell[i]);
        let left = if towards[i] < 0.0 { into } else { 1.0 - into };
        if towards[i] == 0.0 {
            f64::INFINITY
        } else {
            left * apart[i]
        }
    })
}

/// The axis whose next boundary the ray reaches first.
fn nearest_axis(next: Vector) -> usize {
    if next[0] < next[1] && next[0] < next[2] {
        0
    } else if next[1] < next[2] {
        1
    } else {
        2
    }
}

/// The shade of the face that a ray enters by a step along `axis`.
fn face_of(axis: usize, step: [i32; 3]) -> u16 {
    match axis {
        0 => EAST_WEST,
        1 if step[1] < 0 => TOP,
        1 => BOTTOM,
        _ => NORTH_SOUTH,
    }
}

/// The colour that one ray sees.
#[expect(
    clippy::indexing_slicing,
    reason = "every index is an axis, 0 to 2, of an array of 3"
)]
fn trace(grid: &Grid<'_>, paints: &Paints, view: &View, from: Vector, towards: Vector) -> [u8; 3] {
    let mut cell = cell_of(from);
    let step = towards.map(|d| if d < 0.0 { -1 } else { 1 });
    // How far along the ray one block is, and the next block boundary, for each axis.
    let apart = towards.map(|d| 1.0 / d.abs());
    let mut next = first_boundaries(cell, from, towards, apart);
    let mut face = NORTH_SOUTH;
    let mut tint: Option<([u8; 3], u16)> = None;
    let end = f64::from(view.distance);
    let finish = |seen: [u8; 3], tint: Option<([u8; 3], u16)>| {
        tint.map_or(seen, |(colour, over)| blend(seen, colour, over))
    };
    loop {
        if cell[1] <= view.cut
            && let Some(state) = grid.block(cell)
        {
            match paints.get(state) {
                Paint::Clear => {}
                Paint::Tint(colour, over) => {
                    tint.get_or_insert_with(|| (shade(colour, face), over));
                }
                Paint::Solid(colour) => return finish(shade(colour, face), tint),
            }
        }
        let axis = nearest_axis(next);
        if next[axis] > end {
            return finish(SKY, tint);
        }
        cell[axis] += step[axis];
        next[axis] += apart[axis];
        face = face_of(axis, step);
    }
}

/// The pixels of a view, RGB, row by row from the top.
pub(super) fn draw(view: &View, chunks: &[Arc<Chunk>], paints: &Paints) -> Vec<u8> {
    let grid = Grid::new(chunks);
    let camera = Camera::of(view);
    (0..view.height)
        .flat_map(|row| (0..view.width).map(move |column| (column, row)))
        .flat_map(|(column, row)| {
            let (from, towards) = camera.ray(column, row);
            trace(&grid, paints, view, from, towards)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use orewyn_shared::world::images::{Projection, View};
    use orewyn_shared::world::{Chunk, ChunkPos, Dimension, Formats, Strategy};

    use super::{SKY, draw};
    use crate::plugin::host::render::colour::Paints;

    const STONE: u32 = 1;
    const WATER: u32 = 2;

    fn chunk(blocks: &[([i32; 3], u32)]) -> Arc<Chunk> {
        let formats = Formats {
            blocks: Strategy::Blocks { global_bits: 15 },
            biomes: Strategy::Biomes { global_bits: 6 },
        };
        let mut chunk = Chunk::empty(
            ChunkPos { x: 0, z: 0 },
            Dimension {
                min_y: 0,
                height: 32,
                sky_light: true,
            },
            formats,
            0,
            0,
        );
        for ([x, y, z], state) in blocks {
            chunk.set_block(*x, *y, *z, *state);
        }
        Arc::new(chunk)
    }

    /// One pixel, looking straight down on column 8, 8.
    fn down(blocks: &[([i32; 3], u32)], cut: i32) -> Vec<u8> {
        let view = View {
            position: [8.5, 30.0, 8.5].into(),
            yaw: 0.0,
            pitch: 90.0,
            projection: Projection::Orthographic(1.0),
            distance: 64.0,
            width: 1,
            height: 1,
            cut,
        };
        let paints = Paints::from_names(&["air", "stone", "water"]);
        draw(&view, &[chunk(blocks)], &paints)
    }

    #[test]
    fn a_ray_ends_on_the_first_block_below_the_cut() {
        let floor = ([8, 2, 8], STONE);
        let roof = ([8, 10, 8], WATER);
        assert_eq!(down(&[], i32::MAX), SKY);
        assert_eq!(down(&[floor], i32::MAX), [128, 128, 128]);
        assert_ne!(down(&[floor, roof], i32::MAX), [128, 128, 128]);
        assert_eq!(down(&[floor, roof], 9), [128, 128, 128]);
        assert_eq!(down(&[floor], 1), SKY);
    }
}
