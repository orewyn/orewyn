//! Composters: a full one makes bone meal. A click on one is a plugin's.

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::ticks::{Reaction, TickPriority, TickRandom};

use crate::vanilla::blocks::family::Family;
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::State;

/// The level of a composter that is full, which ripens after [`RIPENS`] ticks.
const FULL: u8 = 7;
const RIPENS: u32 = 20;

pub(crate) struct Composter;

fn level(w: &World<'_>, state: State) -> u8 {
    w.prop(state, "level").parse().unwrap_or(0)
}

impl Family for Composter {
    fn tick_after_update(
        &self,
        w: &World<'_>,
        _pos: Pos,
        state: State,
    ) -> Option<(u32, TickPriority)> {
        (level(w, state) == FULL).then_some((RIPENS, TickPriority::Normal))
    }

    fn scheduled_tick(
        &self,
        w: &World<'_>,
        pos: Pos,
        state: State,
        _random: &mut TickRandom,
    ) -> Reaction {
        if level(w, state) != FULL {
            return Reaction::default();
        }
        Reaction {
            blocks: vec![(pos, w.with(state, "level", "8"))],
            effects: w.heard(pos, "block.composter.ready"),
            ..Reaction::default()
        }
    }
}
