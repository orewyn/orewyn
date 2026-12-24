//! Leaves decay away from logs, and ice and snow melt near light.

use orewyn_shared::world::behaviour::{Pos, Side};
use orewyn_shared::world::ticks::{Cause, Reaction};

use super::{Cx, Dice, Growth, set};
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::State;

/// The distance from a log through leaves that a neighbour gives, 7 where it gives none.
fn distance_of(w: &World<'_>, state: State) -> u32 {
    if w.tagged(state, "prevents_nearby_leaf_decay") {
        0
    } else {
        w.prop(state, "distance").parse().unwrap_or(7)
    }
}

/// `updateDistance`.
pub(crate) fn leaf_distance(w: &World<'_>, pos: Pos) -> u32 {
    Side::NEIGHBOUR_ORDER
        .iter()
        .map(|s| distance_of(w, w.get(s.from(pos))) + 1)
        .fold(7, u32::min)
}

pub(crate) struct Leaves;

impl Growth for Leaves {
    fn ticks(&self, w: &World<'_>, state: State) -> bool {
        w.prop(state, "distance") == "7" && w.prop(state, "persistent") == "false"
    }

    fn random(&self, cx: Cx<'_>, _: &mut Dice<'_>) -> Reaction {
        // ponytail: vanilla drops the loot of the leaves. Upgrade path: list removed blocks of ticks.
        Reaction {
            changes: vec![cx.change(Cause::Decay, vec![(cx.pos, cx.w.data.air)])],
            ..Reaction::default()
        }
    }

    fn wants_tick(&self, cx: Cx<'_>) -> Option<u32> {
        (leaf_distance(&cx.w, cx.pos) != cx.number(cx.state, "distance")).then_some(1)
    }

    fn scheduled(&self, cx: Cx<'_>, _: &mut Dice<'_>) -> Reaction {
        let next = cx.set_number(cx.state, "distance", leaf_distance(&cx.w, cx.pos));
        if next == cx.state {
            Reaction::default()
        } else {
            set(vec![(cx.pos, next)])
        }
    }
}

fn water(cx: Cx<'_>) -> Reaction {
    // ponytail: in the Nether vanilla's ice leaves air; a provider does not know its dimension.
    // Upgrade path: the environment attribute `water_evaporates` in `BlockView`.
    cx.fade(cx.default_of("minecraft:water"))
}

pub(crate) struct Ice;

impl Growth for Ice {
    fn random(&self, cx: Cx<'_>, _: &mut Dice<'_>) -> Reaction {
        // Ice takes 1 from the light, so it melts above 10.
        if cx.block_light(cx.pos) > 10 {
            water(cx)
        } else {
            Reaction::default()
        }
    }
}

pub(crate) struct Snow;

impl Growth for Snow {
    fn random(&self, cx: Cx<'_>, _: &mut Dice<'_>) -> Reaction {
        if cx.block_light(cx.pos) > 11 {
            cx.fade(cx.w.data.air)
        } else {
            Reaction::default()
        }
    }
}

/// Ice that a frost walker leaves: it cracks and melts in scheduled ticks.
pub(crate) struct FrostedIce;

/// How many of the six neighbours are frosted ice.
fn neighbours(cx: Cx<'_>) -> usize {
    Side::NEIGHBOUR_ORDER
        .iter()
        .filter(|s| cx.w.same_block(cx.at(s.from(cx.pos)), cx.state))
        .count()
}

impl Growth for FrostedIce {
    fn ticks(&self, _: &World<'_>, _: State) -> bool {
        false
    }

    fn wants_tick(&self, cx: Cx<'_>) -> Option<u32> {
        // Vanilla rolls 60 to 120; the position stands in for the roll.
        let [x, y, z] = cx.pos;
        Some(60 + (x.wrapping_add(y).wrapping_add(z).unsigned_abs() % 61))
    }

    fn scheduled(&self, cx: Cx<'_>, dice: &mut Dice<'_>) -> Reaction {
        let age = cx.number(cx.state, "age");
        let cracks =
            (dice.one_in(3) || neighbours(cx) < 4) && u32::from(cx.daylight(cx.pos)) + age > 10;
        if cracks && age >= 3 {
            return water(cx);
        }
        let mut out = Reaction::default();
        if cracks {
            out = set(vec![(cx.pos, cx.set_number(cx.state, "age", age + 1))]);
        }
        let delay = 20 + dice.below(21);
        out.ticks.push((
            cx.pos,
            delay,
            orewyn_shared::world::ticks::TickPriority::Normal,
        ));
        out
    }
}
