//! Building what a traveller arrives in: a Nether portal (vanilla's
//! `PortalForcer.createPortal`) and the obsidian platform of the End.

use orewyn_shared::world::Dimension;
use orewyn_shared::world::behaviour::{BlockView, Pos};

use crate::kernel::blocks::write::Editor;
use crate::kernel::chunks::{NETHER_PORTAL, WorldChunks};

/// How far from the ideal place a portal is built.
const REACH: i32 = 16;

/// The blocks below the ceiling of a dimension that portals stay under.
fn highest(dimension: Dimension) -> i32 {
    let logical = if dimension == Dimension::NETHER {
        128
    } else {
        dimension.height
    };
    dimension.min_y + logical - 1
}

fn replaceable(chunks: &WorldChunks, pos: Pos) -> bool {
    chunks
        .state(pos)
        .and_then(|s| chunks.traits(s))
        .is_some_and(|t| t.replaceable && !t.fluid)
}

fn solid(chunks: &WorldChunks, pos: Pos) -> bool {
    chunks
        .state(pos)
        .and_then(|s| chunks.traits(s))
        .is_some_and(|t| t.blocks_motion)
}

/// The two horizontal directions of a portal: along it, and in front of it.
#[derive(Clone, Copy)]
struct Frame {
    along: [i32; 2],
    front: [i32; 2],
}

impl Frame {
    /// The block `across` along, `front` in front and `up` above `from`.
    fn at(self, [x, y, z]: Pos, across: i32, front: i32, up: i32) -> Pos {
        [
            x + self.along[0] * across + self.front[0] * front,
            y + up,
            z + self.along[1] * across + self.front[1] * front,
        ]
    }

    /// Whether a frame fits at `origin`, `front` blocks to the side.
    fn fits(self, chunks: &WorldChunks, origin: Pos, front: i32) -> bool {
        (-1..3).all(|across| {
            solid(chunks, self.at(origin, across, front, -1))
                && (0..4).all(|up| replaceable(chunks, self.at(origin, across, front, up)))
        })
    }
}

/// The columns around `center` in the order of vanilla's `spiralAround`: east first, then
/// south.
fn spiral([x, _, z]: Pos) -> impl Iterator<Item = [i32; 2]> {
    const LEGS: [[i32; 2]; 4] = [[1, 0], [0, 1], [-1, 0], [0, -1]];
    // Leg `n` of the spiral is `n / 2 + 1` long.
    // The square is complete part of the way along leg `4 * REACH`.
    let side = usize::try_from(2 * REACH + 1).unwrap_or(0);
    let steps = (0..=4 * REACH).flat_map(|leg| {
        let step = LEGS[usize::try_from(leg % 4).unwrap_or(0)];
        std::iter::repeat_n(step, usize::try_from(leg / 2 + 1).unwrap_or(0))
    });
    let walk = steps.scan([x, z], |at, step| {
        *at = [at[0] + step[0], at[1] + step[1]];
        Some(*at)
    });
    std::iter::once([x, z]).chain(walk).take(side * side)
}

/// The places in one column where a portal can stand: the bottom of each run of free blocks
/// that is high enough.
fn floors(chunks: &WorldChunks, [x, z]: [i32; 2]) -> impl Iterator<Item = Pos> {
    let Dimension { min_y, .. } = chunks.dimension();
    let top = highest(chunks.dimension());
    let mut y = chunks.height(x, z).map_or(min_y - 1, |h| h.min(top));
    std::iter::from_fn(move || {
        while y >= min_y {
            let first = y;
            y -= 1;
            if !replaceable(chunks, [x, first, z]) {
                continue;
            }
            let mut low = first;
            while low > min_y && replaceable(chunks, [x, low - 1, z]) {
                low -= 1;
            }
            y = low - 1;
            let gap = first - low;
            if low + 4 <= top && (gap <= 0 || gap >= 3) {
                return Some([x, low, z]);
            }
        }
        None
    })
}

/// The best place for a portal: the nearest with room for a player on both sides, else the
/// nearest with room for the frame.
fn site(chunks: &WorldChunks, ideal: Pos, frame: Frame) -> Option<Pos> {
    let distance = |p: Pos| -> i64 {
        let squares = p
            .iter()
            .zip(ideal)
            .map(|(a, b)| i64::from(a.abs_diff(b)).pow(2));
        squares.sum()
    };
    let mut roomy: Option<(i64, Pos)> = None;
    let mut narrow: Option<(i64, Pos)> = None;
    for column in spiral(ideal) {
        for at in floors(chunks, column) {
            if !frame.fits(chunks, at, 0) {
                continue;
            }
            let far = distance(at);
            let nearer = |best: Option<(i64, Pos)>| best.is_none_or(|(d, _)| d > far);
            if nearer(roomy) && frame.fits(chunks, at, -1) && frame.fits(chunks, at, 1) {
                roomy = Some((far, at));
            }
            if roomy.is_none() && nearer(narrow) {
                narrow = Some((far, at));
            }
        }
    }
    roomy.or(narrow).map(|(_, at)| at)
}

/// A cleared space on a new ledge of obsidian, for a portal with no room anywhere; its corner.
/// `None` when the dimension is too low for that.
fn ledge(editor: &mut Editor<'_>, ideal: Pos, frame: Frame, obsidian: u32) -> Option<Pos> {
    let dimension = editor.chunks.dimension();
    let low = (dimension.min_y + 1).max(70);
    let high = highest(dimension) - 9;
    if high < low {
        return None;
    }
    let start = [ideal[0], ideal[1].clamp(low, high), ideal[2]];
    let corner = frame.at(start, -1, 0, 0);
    let air = editor.chunks.air();
    for front in -1..2 {
        for across in 0..2 {
            for up in -1..3 {
                let state = if up < 0 { obsidian } else { air };
                editor.set(frame.at(corner, across, front, up), state, true);
            }
        }
    }
    Some(corner)
}

/// Builds a portal near `ideal` and returns a portal block of it; with no room anywhere it
/// stands on a [`ledge`].
pub(super) fn create(editor: &mut Editor<'_>, ideal: Pos, axis_x: bool) -> Option<Pos> {
    let frame = if axis_x {
        Frame {
            along: [1, 0],
            front: [0, 1],
        }
    } else {
        Frame {
            along: [0, 1],
            front: [-1, 0],
        }
    };
    let registry = editor.chunks.registry()?;
    let obsidian = registry.state_id("minecraft:obsidian", &[])?;
    let axis = if axis_x { "x" } else { "z" };
    let portal = registry.state_id(NETHER_PORTAL, &[("axis", axis)])?;
    let corner = match site(editor.chunks, ideal, frame) {
        Some(at) => at,
        None => ledge(editor, ideal, frame, obsidian)?,
    };
    for across in -1..3 {
        for up in -1..4 {
            if across == -1 || across == 2 || up == -1 || up == 3 {
                editor.set(frame.at(corner, across, 0, up), obsidian, true);
            }
        }
    }
    // Without updates, so that the half-built portal does not break.
    for across in 0..2 {
        for up in 0..3 {
            editor.set(frame.at(corner, across, 0, up), portal, false);
        }
    }
    Some(corner)
}

/// The obsidian platform under `spawn` and the air above it (vanilla's
/// `EndPlatformFeature`).
pub(super) fn end_platform(editor: &mut Editor<'_>, [x, y, z]: Pos) {
    let Some(obsidian) = editor
        .chunks
        .registry()
        .and_then(|r| r.state_id("minecraft:obsidian", &[]))
    else {
        return;
    };
    let air = editor.chunks.air();
    for dz in -2..=2 {
        for dx in -2..=2 {
            for dy in -1..3 {
                let pos = [x + dx, y - 1 + dy, z + dz];
                let state = if dy < 0 { obsidian } else { air };
                if editor.chunks.state(pos) != Some(state) {
                    editor.set(pos, state, true);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The order of vanilla's `spiralAround`, which decides between equally near places.
    #[test]
    fn the_spiral_goes_east_then_south_and_covers_its_square() {
        let columns: Vec<[i32; 2]> = spiral([0, 0, 0]).collect();
        let start = [[0, 0], [1, 0], [1, 1], [0, 1], [-1, 1], [-1, 0], [-1, -1]];
        assert_eq!(columns[..start.len()], start);
        let square = (-REACH..=REACH)
            .flat_map(|x| (-REACH..=REACH).map(move |z| [x, z]))
            .filter(|c| !columns.contains(c));
        assert_eq!(square.count(), 0);
    }
}
