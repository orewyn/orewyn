//! Nether portals, which stand only in a whole frame, and end portal frames, which face the
//! player that places them.

use orewyn_shared::world::behaviour::{Pos, Side};
use orewyn_shared::world::portal::{Cell, find};

use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;
use crate::vanilla::blocks::look;
use crate::vanilla::worldgen::features::{State, flag};

pub(crate) struct NetherPortal;

fn cell(w: &World<'_>, pos: Pos) -> Cell {
    let Some(state) = w.view.state(pos) else {
        return Cell::Other;
    };
    if w.flag(state, flag::AIR) || w.tagged(state, "fire") {
        return Cell::Open;
    }
    match w.name(state) {
        "minecraft:nether_portal" => Cell::Portal,
        "minecraft:obsidian" => Cell::Frame,
        _ => Cell::Other,
    }
}

impl Family for NetherPortal {
    fn update(&self, w: &World<'_>, pos: Pos, state: State, side: Side, neighbour: State) -> State {
        let axis_x = w.prop(state, "axis") == "x";
        let along = matches!(side, Side::East | Side::West) == axis_x;
        // A change in front of or behind the portal does not touch its frame.
        if (!look::vertical(side) && !along) || w.same_block(state, neighbour) {
            return state;
        }
        let shape = find(|p| cell(w, p), pos, axis_x, i32::MIN);
        if shape.is_complete() {
            state
        } else {
            w.data.air
        }
    }
}

pub(crate) struct EndPortalFrame;

impl Family for EndPortalFrame {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        cx.facing(cx.look().opposite())
    }
}
