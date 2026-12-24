//! Vanilla's `BubbleColumnBlock`: water sources above magma or soul sand turn into a column of
//! bubbles, and back into water once the block below is gone.

// ponytail: the push and pull on entities is the client's; the server does not check it yet.
// ponytail: a change next to water above soul sand also starts a column; vanilla waits for a
// change below, which needs the side of the update in the interface.

use orewyn_shared::world::behaviour::{Pos, Side};
use orewyn_shared::world::ticks::{Reaction, TickPriority, TickRandom};

use super::{Fluid, Kind};
use crate::vanilla::blocks::family::Family;
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::State;

/// Ticks before water above magma or soul sand turns into bubbles.
const FORM: u32 = 20;
/// Ticks before a column follows a change around it.
const FOLLOW: u32 = 5;
/// The most blocks of one column that change at once; no world is higher.
const HIGHEST: usize = 4096;

/// Water and the column itself.
pub(crate) struct Bubble;

impl Family for Bubble {
    fn tick_after_update(
        &self,
        w: &World<'_>,
        pos: Pos,
        state: State,
    ) -> Option<(u32, TickPriority)> {
        tick_after_update(w, pos, state)
    }

    fn scheduled_tick(
        &self,
        w: &World<'_>,
        pos: Pos,
        state: State,
        _random: &mut TickRandom,
    ) -> Reaction {
        tick(w, pos, state)
    }
}

/// Whether a column can take the block: the column itself, or a water source.
fn occupies(w: &World<'_>, state: State) -> bool {
    w.name(state) == "minecraft:bubble_column"
        || (w.is(state, "LiquidBlock")
            && Fluid::of(w, state).is_some_and(|f| f.kind == Kind::Water && f.source))
}

fn lifts(w: &World<'_>, below: State) -> Option<bool> {
    if w.tagged(below, "minecraft:enables_bubble_column_push_up") {
        return Some(false);
    }
    w.tagged(below, "minecraft:enables_bubble_column_drag_down")
        .then_some(true)
}

/// Vanilla's `getColumnState`: what the block of `state` above `below` should be.
fn column(w: &World<'_>, state: State, below: State) -> State {
    if w.name(below) == "minecraft:bubble_column" {
        return below;
    }
    let block = |name: &str| w.data.states.default_state(name).unwrap_or(state);
    match lifts(w, below) {
        Some(drag) => w.with(
            block("minecraft:bubble_column"),
            "drag",
            if drag { "true" } else { "false" },
        ),
        None if w.name(state) == "minecraft:bubble_column" => block("minecraft:water"),
        None => state,
    }
}

/// The block tick that the water or the column at `pos` wants after a change.
fn tick_after_update(w: &World<'_>, pos: Pos, state: State) -> Option<(u32, TickPriority)> {
    if !occupies(w, state) {
        return None;
    }
    let below = w.get(Side::Down.from(pos));
    let delay = if w.name(state) == "minecraft:bubble_column" {
        let above = w.get(Side::Up.from(pos));
        let grows = w.name(above) != "minecraft:bubble_column" && occupies(w, above);
        (grows || column(w, state, below) != state).then_some(FOLLOW)
    } else {
        lifts(w, below).map(|_| FORM)
    };
    delay.map(|d| (d, TickPriority::Normal))
}

/// Vanilla's `updateColumn` from `pos` up.
fn tick(w: &World<'_>, pos: Pos, state: State) -> Reaction {
    let mut reaction = Reaction::default();
    if !occupies(w, state) {
        return reaction;
    }
    let next = column(w, state, w.get(Side::Down.from(pos)));
    let mut at = pos;
    for _ in 0..HIGHEST {
        let here = w.get(at);
        if !occupies(w, here) {
            break;
        }
        if here != next {
            reaction.blocks.push((at, next));
        }
        at = Side::Up.from(at);
    }
    reaction
}
