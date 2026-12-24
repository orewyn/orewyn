//! 1.20: suspicious sand's block entity becomes the brushable block, and four
//! pottery shards are renamed.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::rename;
use crate::storage::upgrade::block_entities::util::{rename_at, rename_key, str_at};
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    block_entity: Some(block_entity),
    item: Some(item),
    ..Fixer::new(3438, "brushable blocks and pottery shards")
};

const SHARDS: &[(&str, &str)] = &[
    (
        "minecraft:pottery_shard_archer",
        "minecraft:archer_pottery_shard",
    ),
    (
        "minecraft:pottery_shard_prize",
        "minecraft:prize_pottery_shard",
    ),
    (
        "minecraft:pottery_shard_arms_up",
        "minecraft:arms_up_pottery_shard",
    ),
    (
        "minecraft:pottery_shard_skull",
        "minecraft:skull_pottery_shard",
    ),
];

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn block_entity(c: &mut NbtCompound) -> Result<(), FixError> {
    const ID: &[(&str, &str)] = &[("minecraft:suspicious_sand", "minecraft:brushable_block")];
    rename_at(c, "id", ID);
    if str_at(c, "id") == Some("minecraft:brushable_block") {
        rename_key(c, "loot_table", "LootTable");
        rename_key(c, "loot_table_seed", "LootTableSeed");
    }
    rename::pot_sherds(c, SHARDS);
    Ok(())
}

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    rename::item(c, SHARDS)
}
