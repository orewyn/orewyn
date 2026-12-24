//! Coral: blocks, plants and fans die out of water, and plants and fans need a floor or a wall.

use orewyn_shared::world::behaviour::{Pos, Side};
use orewyn_shared::world::ticks::{Cause, Change, Reaction, TickPriority, TickRandom};

use crate::vanilla::blocks::families::torch;
use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::{State, flag};

/// The delay before dry coral dies, and how much may be added.
const DIES: u32 = 60;
const LATER: u32 = 40;
const AROUND: [Side; 6] = [
    Side::Down,
    Side::Up,
    Side::North,
    Side::South,
    Side::West,
    Side::East,
];

pub(crate) struct Coral;

fn fan(w: &World<'_>, state: State) -> bool {
    w.is(state, "BaseCoralFanBlock")
}

/// Whether the coral at `pos` has water in it or beside it.
fn wet(w: &World<'_>, pos: Pos, state: State) -> bool {
    let water = |s| w.flag(s, flag::FLUID_SOURCE | flag::FLUID) && !w.flag(s, flag::LAVA);
    let soaked = |s| water(s) || w.prop(s, "waterlogged") == "true";
    w.prop(state, "waterlogged") == "true"
        || AROUND.into_iter().any(|side| soaked(w.get(side.from(pos))))
}

/// The dead block of a living coral.
fn dead(w: &World<'_>, state: State) -> Option<State> {
    let name = w.name(state).strip_prefix("minecraft:")?;
    if name.starts_with("dead_") {
        return None;
    }
    let dead = w
        .data
        .states
        .default_state(&format!("minecraft:dead_{name}"))?;
    let facing = w.prop(state, "facing");
    let dead = w.with(dead, "waterlogged", "false");
    Some(w.with(dead, "facing", facing))
}

impl Family for Coral {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        if fan(&cx.w, cx.state_of(cx.blocks.first()?, cx.pos)?) {
            return torch::CoralFan.place(cx);
        }
        Some(vec![(cx.pos, cx.block()?)])
    }

    fn survives(&self, w: &World<'_>, pos: Pos, state: State) -> bool {
        if w.is(state, "CoralBlock") {
            true
        } else if fan(w, state) {
            torch::CoralFan.survives(w, pos, state)
        } else {
            w.sturdy(w.get(Side::Down.from(pos)), Side::Up)
        }
    }

    fn tick_after_update(
        &self,
        w: &World<'_>,
        pos: Pos,
        state: State,
    ) -> Option<(u32, TickPriority)> {
        if dead(w, state).is_none() || wet(w, pos, state) {
            return None;
        }
        let [x, y, z] = pos.map(|v| i64::from(v).cast_unsigned());
        let later = TickRandom::new(&[x, y, z]).next_below(LATER);
        Some((DIES + later, TickPriority::Normal))
    }

    fn scheduled_tick(
        &self,
        w: &World<'_>,
        pos: Pos,
        state: State,
        _: &mut TickRandom,
    ) -> Reaction {
        let died = dead(w, state).filter(|_| !wet(w, pos, state));
        let fades = |state| Change {
            cause: Cause::Fade,
            from: pos,
            blocks: vec![(pos, state)],
        };
        Reaction {
            changes: died.map(fades).into_iter().collect(),
            ..Reaction::default()
        }
    }
}
