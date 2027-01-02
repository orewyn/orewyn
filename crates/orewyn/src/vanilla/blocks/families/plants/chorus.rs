//! Chorus plants and flowers, which grow into trees on end stone.

use orewyn_shared::world::behaviour::{Pos, Side};
use orewyn_shared::world::ticks::{Reaction, TickPriority, TickRandom};

use super::name_at;
use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;
use crate::vanilla::blocks::look::{self, HORIZONTAL};
use crate::vanilla::worldgen::features::State;

const PLANT: &str = "minecraft:chorus_plant";
const FLOWER: &str = "minecraft:chorus_flower";
const END_STONE: &str = "minecraft:end_stone";
fn air(w: &World<'_>, pos: Pos) -> bool {
    w.get(pos) == w.data.air
}

/// Whether a plant connects to the block on `side`.
fn joins(w: &World<'_>, pos: Pos, side: Side) -> bool {
    let next = w.get(side.from(pos));
    matches!(w.name(next), PLANT | FLOWER)
        || side == Side::Down && w.tagged(next, "supports_chorus_plant")
}

/// The plant at `pos` with its connections, and with one to each of `more`.
fn connected(w: &World<'_>, pos: Pos, more: &[Side]) -> Option<State> {
    let mut state = w.data.states.default_state(PLANT)?;
    let all = [Side::Down, Side::Up].into_iter().chain(HORIZONTAL);
    for side in all {
        let joined = more.contains(&side) || joins(w, pos, side);
        state = w.with_bool(state, look::name(side), joined);
    }
    Some(state)
}

pub(crate) struct ChorusPlant;

impl ChorusPlant {
    fn holds(w: &World<'_>, pos: Pos) -> bool {
        let base = |at: Pos| {
            let below = w.get(Side::Down.from(at));
            w.name(below) == PLANT || w.tagged(below, "supports_chorus_plant")
        };
        let enclosed = !air(w, Side::Up.from(pos)) && !air(w, Side::Down.from(pos));
        for side in HORIZONTAL {
            if name_at(w, pos, side) != PLANT {
                continue;
            }
            if enclosed {
                return false;
            }
            if base(side.from(pos)) {
                return true;
            }
        }
        base(pos)
    }
}

impl Family for ChorusPlant {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        Some(vec![(cx.pos, connected(&cx.w, cx.pos, &[])?)])
    }

    fn update(&self, w: &World<'_>, pos: Pos, state: State, side: Side, _: State) -> State {
        if !Self::holds(w, pos) {
            return state;
        }
        w.with_bool(state, look::name(side), joins(w, pos, side))
    }

    breaks_by_tick!();
}

pub(crate) struct ChorusFlower;

impl ChorusFlower {
    fn holds(w: &World<'_>, pos: Pos) -> bool {
        let below = name_at(w, pos, Side::Down);
        if matches!(below, PLANT | END_STONE) {
            return true;
        }
        let mut plants = HORIZONTAL.into_iter().filter(|&s| !air(w, s.from(pos)));
        let one = plants.next();
        air(w, Side::Down.from(pos))
            && one.is_some_and(|s| name_at(w, pos, s) == PLANT)
            && plants.next().is_none()
    }
}

impl Family for ChorusFlower {
    breaks_by_tick!();
}
