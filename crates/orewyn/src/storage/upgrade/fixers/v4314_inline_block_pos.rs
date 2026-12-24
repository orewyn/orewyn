//! 4314: positions in three fields become one int array.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{int_at, is_id, rename_key};
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    entity: Some(entity),
    ..Fixer::new(4314, "inline block positions")
};

/// Moves the three numbers at `from` to `[x, y, z]` at `to`, if all are there.
fn join(c: &mut NbtCompound, from: [&str; 3], to: &str) {
    let [x, y, z] = from.map(|key| int_at(c, key));
    let (Some(x), Some(y), Some(z)) = (x, y, z) else {
        return;
    };
    for key in from {
        c.remove(key);
    }
    c.insert(to, Nbt::IntArray(vec![x, y, z]));
}

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    join(c, ["SleepingX", "SleepingY", "SleepingZ"], "sleeping_pos");
    if is_id(c, "minecraft:vex") {
        rename_key(c, "LifeTicks", "life_ticks");
        join(c, ["BoundX", "BoundY", "BoundZ"], "bound_pos");
    } else if is_id(c, "minecraft:phantom") {
        rename_key(c, "Size", "size");
        join(c, ["AX", "AY", "AZ"], "anchor_pos");
    } else if is_id(c, "minecraft:turtle") {
        for key in ["TravelPosX", "TravelPosY", "TravelPosZ"] {
            c.remove(key);
        }
        join(c, ["HomePosX", "HomePosY", "HomePosZ"], "home_pos");
        rename_key(c, "HasEgg", "has_egg");
    } else if ["item_frame", "glow_item_frame", "painting", "leash_knot"]
        .iter()
        .any(|kind| is_id(c, &format!("minecraft:{kind}")))
    {
        join(c, ["TileX", "TileY", "TileZ"], "block_pos");
    }
    Ok(())
}
