//! Kelp and the vines that grow in a line: only the head grows.

use orewyn_shared::world::behaviour::{Pos, Side};
use orewyn_shared::world::ticks::Reaction;

use super::{Cx, Dice, Growth, destroyed};
use crate::vanilla::blocks::family::family;
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::State;

/// Whether the head can grow into a place: water for kelp, air for the vines.
pub(super) fn takes(cx: Cx<'_>, place: Pos) -> bool {
    if cx.w.name(cx.state) == "minecraft:kelp" {
        let there = cx.w.view.state(place);
        there.is_some_and(|s| cx.w.name(s) == "minecraft:water")
    } else {
        cx.empty(place)
    }
}

/// What the tick of [`unheld`] does: the part breaks, unless it holds on again.
fn breaks_unheld(cx: Cx<'_>) -> Reaction {
    if unheld(cx).is_some() {
        destroyed(cx)
    } else {
        Reaction::default()
    }
}

/// A tick later when the part no longer holds on: the placement rules of the family know how.
fn unheld(cx: Cx<'_>) -> Option<u32> {
    (!family(&cx.w, cx.state).survives(&cx.w, cx.pos, cx.state)).then_some(1)
}

/// The head and the body block of each growing plant, and the side that it grows to.
pub(crate) const PLANTS: [(&str, &str, Side); 4] = [
    ("minecraft:kelp", "minecraft:kelp_plant", Side::Up),
    (
        "minecraft:cave_vines",
        "minecraft:cave_vines_plant",
        Side::Down,
    ),
    (
        "minecraft:twisting_vines",
        "minecraft:twisting_vines_plant",
        Side::Up,
    ),
    (
        "minecraft:weeping_vines",
        "minecraft:weeping_vines_plant",
        Side::Down,
    ),
];

pub(crate) struct Head;

/// The rest of the plant only breaks when what held it is gone.
pub(crate) struct Body;

impl Growth for Body {
    fn ticks(&self, _: &World<'_>, _: State) -> bool {
        false
    }

    fn wants_tick(&self, cx: Cx<'_>) -> Option<u32> {
        unheld(cx)
    }

    fn scheduled(&self, cx: Cx<'_>, _: &mut Dice<'_>) -> Reaction {
        breaks_unheld(cx)
    }
}

impl Growth for Head {
    fn ticks(&self, w: &World<'_>, state: State) -> bool {
        w.prop(state, "age") != "25"
    }

    fn random(&self, cx: Cx<'_>, dice: &mut Dice<'_>) -> Reaction {
        let name = cx.w.name(cx.state);
        let Some(&(_, _, side)) = PLANTS.iter().find(|p| p.0 == name) else {
            return Reaction::default();
        };
        let chance = if name == "minecraft:kelp" { 0.14 } else { 0.1 };
        let age = cx.number(cx.state, "age");
        if age >= 25 || !dice.chance(chance) {
            return Reaction::default();
        }
        let place = side.from(cx.pos);
        if !takes(cx, place) {
            return Reaction::default();
        }
        let mut head = cx.set_number(cx.state, "age", age + 1);
        if name == "minecraft:cave_vines" {
            let berries = if dice.chance(0.11) { "true" } else { "false" };
            head = cx.w.with(head, "berries", berries);
        }
        cx.grow(vec![(place, head)])
    }

    fn wants_tick(&self, cx: Cx<'_>) -> Option<u32> {
        unheld(cx)
    }

    fn scheduled(&self, cx: Cx<'_>, _: &mut Dice<'_>) -> Reaction {
        breaks_unheld(cx)
    }
}
