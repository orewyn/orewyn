//! A glass bottle fills from the water source that the player looks at, which stays, as in
//! vanilla.

use orewyn_shared::world::behaviour::{Effect, Held, ItemEdit, ItemUse, Pos, Used, Vary};
use orewyn_shared::world::ticks::Reaction;

use super::{Fluid, Kind, ray};
use crate::vanilla::blocks::level::World;

/// What a player's use of a glass bottle does.
pub(super) fn use_item(w: &World<'_>, used: &ItemUse<'_>) -> Used {
    // As for a bucket: the client uses the bottle in the air after a click on a block.
    if used.clicked.is_some() {
        return Used::NotMine;
    }
    let look = (used.yaw, used.pitch);
    let water = ray::hit(w, used.eyes, look, used.reach, true).filter(|(pos, _)| {
        let fluid = Fluid::of(w, w.get(*pos));
        fluid.is_some_and(|f| matches!(f.kind, Kind::Water))
    });
    let Some((pos, _)) = water else {
        return Used::NotMine;
    };
    let sound = w
        .data
        .sounds
        .named("item.bottle.fill", 1.0, (1.0, Vary::No));
    Used::Done {
        reaction: Reaction {
            effects: sound
                .map(|s| (pos, Effect::PlayerSound(s)))
                .into_iter()
                .collect(),
            ..Reaction::default()
        },
        held: Held::Edited(ItemEdit::WaterBottle),
    }
}

/// The water at `front` fills a dispenser's glass bottle, flowing water too.
pub(crate) fn dispense(w: &World<'_>, front: Pos) -> Used {
    let fluid = Fluid::of(w, w.get(front));
    if !fluid.is_some_and(|f| matches!(f.kind, Kind::Water)) {
        return Used::Refused;
    }
    let sound = w
        .data
        .sounds
        .named("item.bottle.fill", 1.0, (1.0, Vary::No));
    Used::Done {
        reaction: Reaction {
            effects: sound
                .map(|s| (front, Effect::Sound(s)))
                .into_iter()
                .collect(),
            ..Reaction::default()
        },
        held: Held::Edited(ItemEdit::WaterBottle),
    }
}
