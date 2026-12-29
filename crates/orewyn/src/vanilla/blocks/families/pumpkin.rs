//! Shears carve a pumpkin, and its seeds drop.

use orewyn_shared::world::behaviour::{BlockUse, Held, Side, Used};
use orewyn_shared::world::ticks::Reaction;

use crate::vanilla::blocks::level::World;
use crate::vanilla::blocks::look;

/// `ponytail:` the count of `loot_table/carve/pumpkin.json`, written here by hand. Upgrade path:
/// roll the table, when a data pack changes it.
const SEEDS: usize = 4;

/// What a click does to the block at `used.pos`, if it is a pumpkin and the hand holds shears.
pub(crate) fn use_block(w: &World<'_>, used: &BlockUse<'_>) -> Used {
    let state = w.get(used.pos);
    if used.item != Some("minecraft:shears") || w.name(state) != "minecraft:pumpkin" {
        return Used::NotMine;
    }
    // The face looks out of the clicked side, or back at the player for the top and bottom.
    let facing = if look::vertical(used.face) {
        look::horizontal(used.yaw).opposite()
    } else {
        used.face
    };
    let carved = w.data.states.default_state("minecraft:carved_pumpkin");
    let Some(carved) = carved else {
        return Used::NotMine;
    };
    // A spill lands one above the position that it names.
    let in_front = Side::Down.from(facing.from(used.pos));
    Used::Done {
        reaction: Reaction {
            blocks: vec![(used.pos, w.with(carved, "facing", look::name(facing)))],
            effects: w.heard(used.pos, "block.pumpkin.carve"),
            spills: vec![(in_front, "minecraft:pumpkin_seeds".to_owned()); SEEDS],
            ..Reaction::default()
        },
        held: Held::Damage(1),
    }
}
