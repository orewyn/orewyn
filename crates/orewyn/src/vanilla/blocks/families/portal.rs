//! Nether portals, which stand only in a whole frame, and end portal frames, which an eye of
//! ender fills.

use orewyn_shared::world::behaviour::{
    BlockUse, END_PORTAL, EYE as EYE_GOES_IN, Effect, Held, Pos, Side, Used,
};
use orewyn_shared::world::portal::{Cell, find};
use orewyn_shared::world::ticks::Reaction;

use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;
use crate::vanilla::blocks::look;
use crate::vanilla::worldgen::features::{State, flag};

const EYE: &str = "minecraft:ender_eye";
const FRAME: &str = "minecraft:end_portal_frame";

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
        let facing = look::name(cx.look().opposite());
        Some(vec![(cx.pos, cx.w.with(cx.block()?, "facing", facing))])
    }
}

/// The twelve frames around the middle of an end portal, each with the way it faces: inward.
fn ring() -> impl Iterator<Item = ([i32; 2], &'static str)> {
    (-1..=1).flat_map(|i| {
        [
            ([i, -2], "south"),
            ([i, 2], "north"),
            ([-2, i], "east"),
            ([2, i], "west"),
        ]
    })
}

/// The middle of the portal that a filled frame at `filled` completes.
fn completed(w: &World<'_>, filled: Pos) -> Option<Pos> {
    let [x, y, z] = filled;
    let facing = w.prop(w.get(filled), "facing");
    ring()
        .filter(|(_, faces)| *faces == facing)
        .map(|([dx, dz], _)| [x.saturating_sub(dx), y, z.saturating_sub(dz)])
        .find(|&[cx, cy, cz]| {
            ring().all(|([dx, dz], faces)| {
                let at = [cx.saturating_add(dx), cy, cz.saturating_add(dz)];
                let state = w.get(at);
                w.name(state) == FRAME
                    && w.prop(state, "facing") == faces
                    && (at == filled || w.prop(state, "eye") == "true")
            })
        })
}

/// A click with an eye of ender on an empty frame: the eye goes in, and the twelfth one opens
/// the portal.
pub(crate) fn use_eye(w: &World<'_>, used: &BlockUse<'_>) -> Used {
    let state = w.get(used.pos);
    if used.item != Some(EYE) || w.name(state) != FRAME || w.prop(state, "eye") != "false" {
        return Used::NotMine;
    }
    let mut blocks = vec![(used.pos, w.with(state, "eye", "true"))];
    let level = |event| Effect::Level { event, data: 0 };
    let mut effects = vec![(used.pos, level(EYE_GOES_IN))];
    let portal = w.data.states.default_state("minecraft:end_portal");
    if let (Some([x, y, z]), Some(portal)) = (completed(w, used.pos), portal) {
        effects.push(([x, y, z], level(END_PORTAL)));
        for dx in -1..=1 {
            for dz in -1..=1 {
                blocks.push(([x.saturating_add(dx), y, z.saturating_add(dz)], portal));
            }
        }
    }
    Used::Done {
        reaction: Reaction {
            blocks,
            effects,
            ..Reaction::default()
        },
        held: Held::UseOne,
    }
}
