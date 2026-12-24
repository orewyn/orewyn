//! 3084: game events are renamed where sculk listeners name them.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::util::{is_id, rename_at};
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::child;

pub(crate) const FIXER: Fixer = Fixer {
    block_entity: Some(block_entity),
    entity: Some(entity),
    ..Fixer::new(3084, "game event names")
};

const TABLE: &[(&str, &str)] = &[
    ("minecraft:block_press", "minecraft:block_activate"),
    ("minecraft:block_switch", "minecraft:block_activate"),
    ("minecraft:block_unpress", "minecraft:block_deactivate"),
    ("minecraft:block_unswitch", "minecraft:block_deactivate"),
    ("minecraft:drinking_finish", "minecraft:drink"),
    ("minecraft:elytra_free_fall", "minecraft:elytra_glide"),
    ("minecraft:entity_damaged", "minecraft:entity_damage"),
    ("minecraft:entity_dying", "minecraft:entity_die"),
    ("minecraft:entity_killed", "minecraft:entity_die"),
    ("minecraft:mob_interact", "minecraft:entity_interact"),
    ("minecraft:ravager_roar", "minecraft:entity_roar"),
    ("minecraft:ring_bell", "minecraft:block_change"),
    ("minecraft:shulker_close", "minecraft:container_close"),
    ("minecraft:shulker_open", "minecraft:container_open"),
    ("minecraft:wolf_shaking", "minecraft:entity_shake"),
];

fn listener(c: &mut NbtCompound) -> Result<(), FixError> {
    child(c, "listener", |l| {
        child(l, "event", |event| {
            rename_at(event, "game_event", TABLE);
            Ok(())
        })
    })
}

fn block_entity(c: &mut NbtCompound) -> Result<(), FixError> {
    if is_id(c, "minecraft:sculk_sensor") || is_id(c, "minecraft:sculk_shrieker") {
        listener(c)?;
    }
    Ok(())
}

fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    if is_id(c, "minecraft:warden") || is_id(c, "minecraft:allay") {
        listener(c)?;
    }
    Ok(())
}
