//! Big dripleaves and their stems.

use orewyn_shared::world::behaviour::{Pos, Side};
use orewyn_shared::world::ticks::{Reaction, TickPriority, TickRandom};

use super::{breaks_soon, broken, name_at};
use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;
use crate::vanilla::blocks::look;
use crate::vanilla::worldgen::features::State;

const LEAF: &str = "minecraft:big_dripleaf";
const STEM: &str = "minecraft:big_dripleaf_stem";

/// Whether what is below `pos` carries a leaf or a stem.
fn carried(w: &World<'_>, pos: Pos) -> bool {
    let below = w.get(Side::Down.from(pos));
    matches!(w.name(below), LEAF | STEM) || w.tagged(below, "supports_big_dripleaf")
}

pub(crate) struct BigDripleaf;

impl Family for BigDripleaf {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let below = cx.w.get(Side::Down.from(cx.pos));
        let facing = match cx.w.name(below) {
            LEAF | STEM => cx.w.prop(below, "facing"),
            _ => look::name(cx.look().opposite()),
        };
        Some(vec![(cx.pos, cx.w.with(cx.block()?, "facing", facing))])
    }

    /// A leaf on a leaf turns the lower one into a stem.
    fn update(&self, w: &World<'_>, pos: Pos, state: State, side: Side, neighbour: State) -> State {
        let under_leaf = side == Side::Up && w.name(neighbour) == LEAF;
        match w.data.states.default_state(STEM) {
            Some(stem) if under_leaf && carried(w, pos) => {
                let stem = w.with(stem, "facing", w.prop(state, "facing"));
                w.with(stem, "waterlogged", w.prop(state, "waterlogged"))
            }
            _ => state,
        }
    }

    fn survives(&self, w: &World<'_>, pos: Pos, _: State) -> bool {
        carried(w, pos)
    }
}

pub(crate) struct BigDripleafStem;

impl BigDripleafStem {
    fn holds(w: &World<'_>, pos: Pos) -> bool {
        let below = w.get(Side::Down.from(pos));
        let held = w.name(below) == STEM || w.tagged(below, "supports_big_dripleaf");
        held && matches!(name_at(w, pos, Side::Up), STEM | LEAF)
    }
}

impl Family for BigDripleafStem {
    fn survives(&self, w: &World<'_>, pos: Pos, _: State) -> bool {
        Self::holds(w, pos)
    }

    fn breaks_unsupported(&self) -> bool {
        false
    }

    fn tick_after_update(&self, w: &World<'_>, pos: Pos, _: State) -> Option<(u32, TickPriority)> {
        breaks_soon(Self::holds(w, pos))
    }

    fn scheduled_tick(&self, w: &World<'_>, pos: Pos, _: State, _: &mut TickRandom) -> Reaction {
        broken(Self::holds(w, pos), pos)
    }
}
