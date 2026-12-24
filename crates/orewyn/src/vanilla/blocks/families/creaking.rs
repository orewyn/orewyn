//! The creaking heart: between two pale oak logs that lie the way it does, it is no longer
//! uprooted (`CreakingHeartBlock`).
//!
//! `ponytail:` it never wakes, since there is no creaking. Upgrade path: the creaking mob and
//! the heart's block entity.

use orewyn_shared::world::behaviour::{Pos, Side};
use orewyn_shared::world::ticks::{Reaction, TickPriority, TickRandom};

use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::State;

const STATE: &str = "creaking_heart_state";
/// The ticks until a heart that lost a log is uprooted: its block entity looks this often.
const NOTICES: u32 = 20;

pub(crate) struct CreakingHeart;

/// Whether pale oak logs on both ends lie along `axis`.
fn rooted(w: &World<'_>, pos: Pos, axis: &str) -> bool {
    let ends = match axis {
        "x" => [Side::West, Side::East],
        "z" => [Side::North, Side::South],
        _ => [Side::Down, Side::Up],
    };
    ends.into_iter().all(|side| {
        let log = w.get(side.from(pos));
        w.tagged(log, "pale_oak_logs") && w.prop(log, "axis") == axis
    })
}

/// The heart as its logs make it.
fn settled(w: &World<'_>, pos: Pos, state: State) -> State {
    let next = match (rooted(w, pos, w.prop(state, "axis")), w.prop(state, STATE)) {
        (false, _) => "uprooted",
        (true, "uprooted") => "dormant",
        (true, kept) => kept,
    };
    w.with(state, STATE, next)
}

impl Family for CreakingHeart {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let axis = match cx.face {
            Side::West | Side::East => "x",
            Side::North | Side::South => "z",
            _ => "y",
        };
        let state = cx.w.with(cx.block()?, "axis", axis);
        Some(vec![(cx.pos, settled(&cx.w, cx.pos, state))])
    }

    fn tick_after_update(
        &self,
        w: &World<'_>,
        pos: Pos,
        state: State,
    ) -> Option<(u32, TickPriority)> {
        // Logs that come take it at once; the heart notices later that they are gone.
        let next = settled(w, pos, state);
        let delay = if w.prop(next, STATE) == "uprooted" {
            NOTICES
        } else {
            1
        };
        (next != state).then_some((delay, TickPriority::Normal))
    }

    fn scheduled_tick(
        &self,
        w: &World<'_>,
        pos: Pos,
        state: State,
        _: &mut TickRandom,
    ) -> Reaction {
        let next = settled(w, pos, state);
        Reaction {
            blocks: (next != state).then_some((pos, next)).into_iter().collect(),
            ..Reaction::default()
        }
    }
}
