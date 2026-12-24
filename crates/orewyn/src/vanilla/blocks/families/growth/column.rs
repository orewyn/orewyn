//! Sugar cane and cactus grow up to three blocks tall and break a tick after their support.

use orewyn_shared::world::behaviour::Side;
use orewyn_shared::world::ticks::Reaction;

use super::{Cx, Dice, Growth, set};

/// The scheduled tick of a block that cannot stay where it is.
pub(super) fn breaks(cx: Cx<'_>) -> Reaction {
    if cx.survives(cx.pos, cx.state) {
        Reaction::default()
    } else {
        set(vec![(cx.pos, cx.w.data.air)])
    }
}

pub(super) fn unsupported(cx: Cx<'_>) -> Option<u32> {
    (!cx.survives(cx.pos, cx.state)).then_some(1)
}

pub(crate) struct SugarCane;

impl Growth for SugarCane {
    fn random(&self, cx: Cx<'_>, _: &mut Dice<'_>) -> Reaction {
        let above = Side::Up.from(cx.pos);
        if !cx.empty(above) || cx.run(Side::Down, 2) >= 2 {
            return Reaction::default();
        }
        let age = cx.number(cx.state, "age");
        if age < 15 {
            return set(vec![(cx.pos, cx.set_number(cx.state, "age", age + 1))]);
        }
        cx.grow(vec![
            (above, cx.default_of(cx.w.name(cx.state))),
            (cx.pos, cx.set_number(cx.state, "age", 0)),
        ])
    }

    fn wants_tick(&self, cx: Cx<'_>) -> Option<u32> {
        unsupported(cx)
    }

    fn scheduled(&self, cx: Cx<'_>, _: &mut Dice<'_>) -> Reaction {
        breaks(cx)
    }
}

pub(crate) struct Cactus;

impl Growth for Cactus {
    fn random(&self, cx: Cx<'_>, dice: &mut Dice<'_>) -> Reaction {
        let above = Side::Up.from(cx.pos);
        if !cx.empty(above) {
            return Reaction::default();
        }
        let height = cx.run(Side::Down, 2) + 1;
        let age = cx.number(cx.state, "age");
        if height == 3 && age == 15 {
            return Reaction::default();
        }
        let older = (age < 15).then(|| (cx.pos, cx.set_number(cx.state, "age", age + 1)));
        if age == 8 && cx.survives(above, cx.default_of(cx.w.name(cx.state))) {
            let chance = if height >= 3 { 0.25 } else { 0.1 };
            if dice.chance(chance) {
                let flower = cx.default_of("minecraft:cactus_flower");
                let mut out = cx.grow(vec![(above, flower)]);
                out.blocks.extend(older);
                return out;
            }
        } else if age == 15 && height < 3 {
            return cx.grow(vec![
                (above, cx.default_of(cx.w.name(cx.state))),
                (cx.pos, cx.set_number(cx.state, "age", 0)),
            ]);
        }
        set(older.into_iter().collect())
    }

    fn wants_tick(&self, cx: Cx<'_>) -> Option<u32> {
        unsupported(cx)
    }

    fn scheduled(&self, cx: Cx<'_>, _: &mut Dice<'_>) -> Reaction {
        breaks(cx)
    }
}
