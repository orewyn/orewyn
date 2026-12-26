#![no_main]

use libfuzzer_sys::fuzz_target;
use orewyn::model::world_upgrade::{
    UPGRADE_BLOCK_ENTITY, UPGRADE_CHUNK, UPGRADE_ENTITIES, UPGRADE_LEVEL, WorldUpgrader,
};
use orewyn::storage::upgrade::VanillaUpgrade;

// Any bytes as NBT of any kind and any DataVersion: the upgrade never panics.
fuzz_target!(|data: &[u8]| {
    let [kind, a, b, nbt @ ..] = data else {
        return;
    };
    let kind = [
        UPGRADE_CHUNK,
        UPGRADE_LEVEL,
        UPGRADE_BLOCK_ENTITY,
        UPGRADE_ENTITIES,
    ][usize::from(*kind % 4)];
    let from = 2860 + i32::from(u16::from_le_bytes([*a, *b]) % 2282);
    let _ = VanillaUpgrade::new(5141).upgrade(kind, from, nbt);
});
