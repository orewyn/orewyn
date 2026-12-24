//! Campfires: they face the way who places them looks, smoke high over a hay bale, and a
//! shovel or water puts them out (`CampfireBlock`).

use orewyn_shared::world::behaviour::{BlockUse, Effect, Held, Pos, Side, Used};
use orewyn_shared::world::ticks::Reaction;

use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;
use crate::vanilla::blocks::look;
use crate::vanilla::worldgen::features::State;

/// The level event of a fire that a shovel puts out.
const DOUSED: i32 = 1009;

pub(crate) struct Campfire;

fn signals(w: &World<'_>, state: State, below: State) -> State {
    let hay = w.name(below) == "minecraft:hay_block";
    w.with(state, "signal_fire", if hay { "true" } else { "false" })
}

impl Family for Campfire {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let state = cx.block()?;
        let lit = if cx.w.prop(state, "waterlogged") == "true" {
            "false"
        } else {
            "true"
        };
        let state = cx.w.with(state, "lit", lit);
        let state = cx.w.with(state, "facing", look::name(cx.look()));
        let below = cx.w.get(Side::Down.from(cx.pos));
        Some(vec![(cx.pos, signals(&cx.w, state, below))])
    }

    fn update(&self, w: &World<'_>, _: Pos, state: State, side: Side, neighbour: State) -> State {
        if side == Side::Down {
            signals(w, state, neighbour)
        } else {
            state
        }
    }
}

/// A shovel on a lit campfire puts it out.
pub(crate) fn use_block(w: &World<'_>, used: &BlockUse<'_>) -> Used {
    let state = w.get(used.pos);
    let shovel = used.item.is_some_and(|i| i.ends_with("_shovel"));
    if !shovel || !w.is(state, "CampfireBlock") || w.prop(state, "lit") != "true" {
        return Used::NotMine;
    }
    let event = Effect::Level {
        event: DOUSED,
        data: 0,
    };
    Used::Done {
        reaction: Reaction {
            blocks: vec![(used.pos, w.with(state, "lit", "false"))],
            effects: vec![(used.pos, event)],
            ..Reaction::default()
        },
        held: Held::Damage(1),
    }
}
