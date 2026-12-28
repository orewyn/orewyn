//! Lava sets fire to what lies near it, as in vanilla.

use crate::vanilla::worldgen::features::flag;
use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::ticks::{Cause, Change, Reaction, TickRandom};

use super::spread::fire_is_off;
use super::state_at;
use crate::vanilla::blocks::level::World;
use crate::vanilla::blocks::look::ORDINAL;

/// One random tick of lava.
pub(crate) fn tick(w: &World<'_>, pos: Pos, random: &mut TickRandom) -> Reaction {
    let lit = |to: Pos, state: u32| Change {
        cause: Cause::Ignite,
        from: pos,
        blocks: vec![(to, state)],
    };
    let mut reaction = Reaction::default();
    if fire_is_off(w) {
        return reaction;
    }
    let passes = random.next_below(3);
    let offset = |random: &mut TickRandom| random.next_below(3).cast_signed() - 1;
    let [mut x, mut y, mut z] = pos;
    // A walk upwards that stops at the first block that can catch.
    for _ in 0..passes {
        x += offset(random);
        y += 1;
        z += offset(random);
        let Some(there) = w.view.state([x, y, z]) else {
            return reaction;
        };
        if w.flag(there, flag::AIR) {
            let fuel = |s: &_| {
                let beside = orewyn_shared::world::behaviour::Side::from(*s, [x, y, z]);
                w.data.lava_lights(w.get(beside))
            };
            if ORDINAL.iter().any(fuel)
                && let Some(fire) = state_at(w, [x, y, z])
            {
                reaction.changes.push(lit([x, y, z], fire));
                return reaction;
            }
        } else if w.tagged(there, "blocks_lava_fire_spread") {
            return reaction;
        }
    }
    if passes > 0 {
        return reaction;
    }
    // Or flames on top of what lies beside the lava.
    for _ in 0..3 {
        let [x, y, z] = pos;
        let at = [x + offset(random), y, z + offset(random)];
        let Some(there) = w.view.state(at) else {
            return reaction;
        };
        let above = [at[0], y + 1, at[2]];
        // An earlier try may have lit it.
        let taken = reaction.changes.iter().any(|c| c.blocks[0].0 == above);
        let free = !taken && w.view.state(above).is_some_and(|s| w.flag(s, flag::AIR));
        if free
            && w.data.lava_lights(there)
            && let Some(fire) = state_at(w, at)
        {
            reaction.changes.push(lit(above, fire));
        }
    }
    reaction
}
