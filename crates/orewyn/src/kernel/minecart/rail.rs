//! The geometry of the rail shapes, as `AbstractMinecart.EXITS` and `OldMinecartBehavior`
//! have it.

use orewyn_shared::world::behaviour::{BlockView, Pos};

use super::block_of;
use crate::kernel::chunks::WorldChunks;

/// What a rail does to the cart on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Plain,
    /// A powered rail, which pushes when it is on and brakes when it is off.
    Powered(bool),
    Activator(bool),
}

/// The way from the middle of a rail block to one end of it, in blocks.
pub(super) type Exit = [i32; 3];

/// One rail block.
#[derive(Debug, Clone, Copy)]
pub(super) struct Rail {
    pub kind: Kind,
    pub exits: [Exit; 2],
    /// Uphill is toward the exit of the same height.
    pub ascending: Option<&'static str>,
}

const WEST: Exit = [-1, 0, 0];
const EAST: Exit = [1, 0, 0];
const NORTH: Exit = [0, 0, -1];
const SOUTH: Exit = [0, 0, 1];

const fn below([x, y, z]: Exit) -> Exit {
    [x, y - 1, z]
}

fn exits(shape: &str) -> Option<([Exit; 2], Option<&'static str>)> {
    Some(match shape {
        "north_south" => ([NORTH, SOUTH], None),
        "east_west" => ([WEST, EAST], None),
        "ascending_east" => ([below(WEST), EAST], Some("east")),
        "ascending_west" => ([WEST, below(EAST)], Some("west")),
        "ascending_north" => ([NORTH, below(SOUTH)], Some("north")),
        "ascending_south" => ([below(NORTH), SOUTH], Some("south")),
        "south_east" => ([SOUTH, EAST], None),
        "south_west" => ([SOUTH, WEST], None),
        "north_west" => ([NORTH, WEST], None),
        "north_east" => ([NORTH, EAST], None),
        _ => return None,
    })
}

/// The rail that the block state is, if it is one.
pub(super) fn of_state(chunks: &WorldChunks, state: u32) -> Option<Rail> {
    let registry = chunks.registry()?;
    let name = registry.block_name(state)?;
    if !matches!(
        name,
        "minecraft:rail"
            | "minecraft:powered_rail"
            | "minecraft:detector_rail"
            | "minecraft:activator_rail"
    ) {
        return None;
    }
    let info = registry.state(state)?;
    let value = |key: &str| info.pairs().find(|(k, _)| *k == key).map(|(_, v)| v);
    let powered = value("powered") == Some("true");
    let kind = match name {
        "minecraft:powered_rail" => Kind::Powered(powered),
        "minecraft:activator_rail" => Kind::Activator(powered),
        _ => Kind::Plain,
    };
    let (exits, ascending) = exits(value("shape")?)?;
    Some(Rail {
        kind,
        exits,
        ascending,
    })
}

/// Whether a rail of any kind is at `pos`.
pub(crate) fn is_rail(chunks: &WorldChunks, pos: Pos) -> bool {
    at(chunks, pos).is_some()
}

pub(super) fn at(chunks: &WorldChunks, pos: Pos) -> Option<Rail> {
    of_state(chunks, chunks.state(pos)?)
}

/// The block of the rail that a cart at `position` rides, or else the block that it is in.
pub(super) fn under(chunks: &WorldChunks, position: [f64; 3]) -> Pos {
    let [x, y, z] = block_of(position);
    if at(chunks, [x, y - 1, z]).is_some() {
        [x, y - 1, z]
    } else {
        [x, y, z]
    }
}

/// The two ends of a rail at `pos`, at the height that a cart rides.
pub(super) fn ends([i, j, k]: Pos, rail: &Rail) -> [[f64; 3]; 2] {
    rail.exits.map(|[x, y, z]| {
        [
            f64::from(i) + 0.5 + f64::from(x) * 0.5,
            f64::from(j) + 0.0625 + f64::from(y) * 0.5,
            f64::from(k) + 0.5 + f64::from(z) * 0.5,
        ]
    })
}

/// The point of the track next to `position` (`OldMinecartBehavior.getPos`).
pub(super) fn on_track(chunks: &WorldChunks, position: [f64; 3]) -> Option<[f64; 3]> {
    let pos = under(chunks, position);
    let rail = at(chunks, pos)?;
    let [[x0, y0, z0], [x1, y1, z1]] = ends(pos, &rail);
    let [x, _, z] = position;
    let (dx, dy, dz) = (x1 - x0, (y1 - y0) * 2.0, z1 - z0);
    let t = if dx == 0.0 {
        z - f64::from(pos[2])
    } else if dz == 0.0 {
        x - f64::from(pos[0])
    } else {
        ((x - x0) * dx + (z - z0) * dz) * 2.0
    };
    let mut point = [x0 + dx * t, y0 + dy * t, z0 + dz * t];
    if dy < 0.0 {
        point[1] += 1.0;
    } else if dy > 0.0 {
        point[1] += 0.5;
    }
    Some(point)
}
