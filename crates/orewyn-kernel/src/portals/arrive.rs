//! Where in the portal at the other end a traveller appears: at the same place across and up as it
//! stood in the portal that it left.

use orewyn_shared::world::Dimension;
use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::border::Bounds;
use orewyn_shared::world::poi::poi_type;

use super::{HALF_WIDTH, HEIGHT};
use crate::kernel::chunks::{NETHER_PORTAL, WorldChunks};
use crate::kernel::region::Position;

/// The most blocks of a portal across or up.
const MOST: i32 = 21;

/// How a player stood in the portal that it left.
#[derive(Debug, Clone, Copy)]
pub(super) struct Entry {
    axis_x: bool,
    /// The part of the free width and height at which it stood, 0 to 1.
    across: f64,
    up: f64,
    /// How far in front of the middle of the portal.
    forward: f64,
}

/// The portal around one of its blocks: the lowest corner, and the size.
struct Rectangle {
    corner: Pos,
    axis_x: bool,
    width: i32,
    height: i32,
}

/// Whether a portal block's state spans the x axis.
fn spans_x(chunks: &WorldChunks, state: u32) -> Option<bool> {
    let info = chunks.registry()?.state(state)?;
    Some(info.pairs().any(|p| p == ("axis", "x")))
}

// ponytail: the column and row through `block`, which is the whole of a portal that a frame
// holds. Upgrade path: vanilla's largest rectangle, for irregular portal blocks of plugins.
fn rectangle(chunks: &WorldChunks, block: Pos) -> Option<Rectangle> {
    let state = chunks.state(block)?;
    let axis_x = spans_x(chunks, state)?;
    let step = if axis_x { [1, 0, 0] } else { [0, 0, 1] };
    let run = |from: Pos, [dx, dy, dz]: Pos| {
        (1..MOST)
            .take_while(|i| {
                let at = [from[0] + dx * i, from[1] + dy * i, from[2] + dz * i];
                chunks.state(at) == Some(state)
            })
            .count()
    };
    let count = |from, to| i32::try_from(run(from, to)).unwrap_or(0);
    let down = count(block, [0, -1, 0]);
    let back = count(block, step.map(|v: i32| -v));
    let corner = [
        block[0] - step[0] * back,
        block[1] - down,
        block[2] - step[2] * back,
    ];
    Some(Rectangle {
        corner,
        axis_x,
        width: 1 + count(corner, step),
        height: 1 + count(corner, [0, 1, 0]),
    })
}

/// The share of the free space at which `offset` is, `middle` when there is none.
fn share(offset: f64, free: f64, middle: f64) -> f64 {
    if free > 0.0 {
        (offset / free).clamp(0.0, 1.0)
    } else {
        middle
    }
}

impl Entry {
    /// How a player at `at` stands in the portal of `block`.
    pub(super) fn new(chunks: &WorldChunks, block: Pos, at: Position) -> Option<Self> {
        let r = rectangle(chunks, block)?;
        let [x, y, z] = r.corner.map(f64::from);
        let (across, low, forward, side) = if r.axis_x {
            (at.x, x, at.z, z)
        } else {
            (at.z, z, at.x, x)
        };
        Some(Self {
            axis_x: r.axis_x,
            across: share(
                across - low - HALF_WIDTH,
                f64::from(r.width) - 2.0 * HALF_WIDTH,
                0.5,
            ),
            up: share(at.y - y, f64::from(r.height) - HEIGHT, 0.0),
            forward: forward - side - 0.5,
        })
    }

    pub(super) const fn axis_x(&self) -> bool {
        self.axis_x
    }

    /// The position in the portal of `block`, and how far the player turns to leave it.
    pub(super) fn exit(&self, chunks: &WorldChunks, block: Pos) -> Option<([f64; 3], f32)> {
        let r = rectangle(chunks, block)?;
        let across = HALF_WIDTH + (f64::from(r.width) - 2.0 * HALF_WIDTH) * self.across;
        let up = (f64::from(r.height) - HEIGHT) * self.up;
        let forward = 0.5 + self.forward;
        let [x, y, z] = r.corner.map(f64::from);
        let position = if r.axis_x {
            [x + across, y + up, z + forward]
        } else {
            [x + forward, y + up, z + across]
        };
        let turn = if r.axis_x == self.axis_x { 0.0 } else { 90.0 };
        Some((position, turn))
    }
}

/// The farthest block that a scaled position can name.
const BORDER: f64 = 29_999_872.0;

/// Vanilla's coordinate scale: a block in the Nether is eight elsewhere.
fn scale(dimension: Dimension) -> f64 {
    if dimension == Dimension::NETHER {
        8.0
    } else {
        1.0
    }
}

/// The ideal place of the portal back, from where a player is in the source world.
pub(super) fn scaled([x, y, z]: [f64; 3], from: Dimension, to: Dimension) -> Pos {
    let factor = scale(from) / scale(to);
    #[allow(clippy::cast_possible_truncation, reason = "clamped first")]
    let block = |v: f64| v.clamp(-BORDER, BORDER).floor() as i32;
    [block(x * factor), block(y), block(z * factor)]
}

/// The nearest portal block, and of equally near ones the lowest.
pub(super) fn closest(chunks: &WorldChunks, to: Pos, radius: i32, bounds: Bounds) -> Option<Pos> {
    let found = chunks.survey(to, radius, poi_type(NETHER_PORTAL).into_iter().collect())?;
    let found = found.finish().unwrap_or_else(|why| {
        tracing::error!(exception.message = %why, "stored portals were not read");
        Vec::new()
    });
    let inside = found
        .into_iter()
        .map(|p| <[i32; 3]>::from(p.pos))
        .filter(|[x, _, z]| bounds.contains(f64::from(*x), f64::from(*z), 0.0));
    inside.min_by_key(|p| {
        let distance: i64 = p
            .iter()
            .zip(to)
            .map(|(a, b)| i64::from(a.abs_diff(b)).pow(2))
            .sum();
        (distance, p[1], p[0], p[2])
    })
}
