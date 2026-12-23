//! Kelp and the vines that grow in a line: only the head grows.

use orewyn_world::behaviour::Side;
use orewyn_world::ticks::Reaction;

use super::{Cx, Dice, Growth, set};
use crate::blocks::family::family;
use crate::blocks::level::World;
use crate::worldgen::features::State;

/// A tick later when the part no longer holds on: the placement rules of the family know how.
fn unheld(cx: Cx<'_>) -> Option<u32> {
    (!family(&cx.w, cx.state).survives(&cx.w, cx.pos, cx.state)).then_some(1)
}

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
        if unheld(cx).is_some() {
            set(vec![(cx.pos, cx.w.data.air)])
        } else {
            Reaction::default()
        }
    }
}

impl Growth for Head {
    fn ticks(&self, w: &World<'_>, state: State) -> bool {
        w.prop(state, "age") != "25"
    }

    fn random(&self, cx: Cx<'_>, dice: &mut Dice<'_>) -> Reaction {
        let name = cx.w.name(cx.state);
        let kelp = name == "minecraft:kelp";
        let (side, chance) = match name {
            "minecraft:kelp" => (Side::Up, 0.14),
            "minecraft:twisting_vines" => (Side::Up, 0.1),
            _ => (Side::Down, 0.1),
        };
        let age = cx.number(cx.state, "age");
        if age >= 25 || !dice.chance(chance) {
            return Reaction::default();
        }
        let place = side.from(cx.pos);
        let there = cx.w.view.state(place);
        let free = if kelp {
            there.is_some_and(|s| cx.w.name(s) == "minecraft:water")
        } else {
            cx.empty(place)
        };
        if !free {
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
        if unheld(cx).is_some() {
            set(vec![(cx.pos, cx.w.data.air)])
        } else {
            Reaction::default()
        }
    }
}
