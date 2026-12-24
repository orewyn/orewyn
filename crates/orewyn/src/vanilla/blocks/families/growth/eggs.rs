//! Turtle and sniffer eggs crack. They hatch when mobs exist (0.3.x), so the last crack stays.

use orewyn_shared::world::behaviour::Side;
use orewyn_shared::world::ticks::{Reaction, TickPriority};

use super::{Cx, Dice, Growth};
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::State;

fn crack(cx: Cx<'_>) -> Reaction {
    let hatch = cx.number(cx.state, "hatch");
    if hatch >= 2 {
        return Reaction::default();
    }
    cx.grow(vec![(cx.pos, cx.set_number(cx.state, "hatch", hatch + 1))])
}

pub(crate) struct Turtle;

impl Growth for Turtle {
    fn random(&self, cx: Cx<'_>, dice: &mut Dice<'_>) -> Reaction {
        // ponytail: vanilla is far likelier to crack an egg in a window before dawn, which the
        // timeline gives. Upgrade path: the day time in `BlockView`.
        let sand = cx.w.tagged(cx.at(Side::Down.from(cx.pos)), "sand");
        if sand && dice.one_in(500) {
            crack(cx)
        } else {
            Reaction::default()
        }
    }
}

pub(crate) struct Sniffer;

/// The ticks of one of the three stages: half as long on moss.
fn stage(cx: Cx<'_>) -> u32 {
    let boost =
        cx.w.tagged(cx.at(Side::Down.from(cx.pos)), "sniffer_egg_hatch_boost");
    if boost { 4000 } else { 8000 }
}

impl Growth for Sniffer {
    fn ticks(&self, _: &World<'_>, _: State) -> bool {
        false
    }

    fn wants_tick(&self, cx: Cx<'_>) -> Option<u32> {
        (cx.number(cx.state, "hatch") < 2).then(|| stage(cx))
    }

    fn scheduled(&self, cx: Cx<'_>, dice: &mut Dice<'_>) -> Reaction {
        let mut out = crack(cx);
        if cx.number(cx.state, "hatch") < 1 {
            let delay = stage(cx) + dice.below(300);
            out.ticks.push((cx.pos, delay, TickPriority::Normal));
        }
        out
    }
}
