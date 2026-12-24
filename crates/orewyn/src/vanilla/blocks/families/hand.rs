//! The blocks of this folder that answer a click with what is in the hand.

use orewyn_shared::world::behaviour::{BlockUse, Held, Used};
use orewyn_shared::world::ticks::TickRandom;

use super::{beehive, cake, campfire, cauldron, composter, egg, pots, statue};
use crate::vanilla::blocks::level::World;

/// What a click does to the block at `used.pos`, if one of them answers.
pub(crate) fn use_block(w: &World<'_>, used: &BlockUse<'_>, random: &mut TickRandom) -> Used {
    let answers: [fn(&World<'_>, &BlockUse<'_>) -> Used; 6] = [
        cauldron::use_block,
        pots::use_block,
        cake::use_block,
        campfire::use_block,
        beehive::use_block,
        statue::use_block,
    ];
    let mut answer = composter::use_block(w, used, random);
    for ask in answers {
        if matches!(answer, Used::Done { .. }) {
            return answer;
        }
        answer = ask(w, used);
    }
    if matches!(answer, Used::Done { .. }) {
        return answer;
    }
    match egg::teleport(w, used.pos, random) {
        Some(reaction) => Used::Done {
            reaction,
            held: Held::Keep,
        },
        None => Used::NotMine,
    }
}
