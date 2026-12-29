//! The blocks of this folder that answer a click with what is in the hand.

use orewyn_shared::world::behaviour::{BlockUse, Held, Used};
use orewyn_shared::world::ticks::TickRandom;

use super::{beehive, cake, campfire, cauldron, composter, egg, pots, pumpkin, statue};
use crate::vanilla::blocks::level::World;

/// What a click does to the block at `used.pos`, if one of them answers.
/// `hives` says whether a full hive gives its honey.
pub(crate) fn use_block(
    w: &World<'_>,
    used: &BlockUse<'_>,
    random: &mut TickRandom,
    hives: bool,
) -> Used {
    let honey = if hives {
        beehive::use_block
    } else {
        |_: &World<'_>, _: &BlockUse<'_>| Used::NotMine
    };
    let answers: [fn(&World<'_>, &BlockUse<'_>) -> Used; 7] = [
        cauldron::use_block,
        pots::use_block,
        cake::use_block,
        campfire::use_block,
        honey,
        statue::use_block,
        pumpkin::use_block,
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
