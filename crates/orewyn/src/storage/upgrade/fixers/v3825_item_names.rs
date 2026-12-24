//! 1.20.5: the names of explorer maps and ominous banners are item names, not custom
//! ones; trial spawner fields move into `normal_config`.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::text::translate_key;
use crate::storage::upgrade::block_entities::util::{compound, rename_key, str_at, text_tag};
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::child;

pub(crate) const FIXER: Fixer = Fixer {
    block_entity: Some(block_entity),
    item: Some(item),
    ..Fixer::new(3825, "item names and trial spawner config")
};

pub(crate) const OMINOUS_BANNER: &str = "block.minecraft.ominous_banner";

const MAP_NAMES: &str = "filled_map.buried_treasure filled_map.explorer_jungle \
    filled_map.explorer_swamp filled_map.mansion filled_map.monument filled_map.trial_chambers \
    filled_map.village_desert filled_map.village_plains filled_map.village_savanna \
    filled_map.village_snowy filled_map.village_taiga";

const SPAWNER_KEYS: &[&str] = &[
    "spawn_range",
    "total_mobs",
    "simultaneous_mobs",
    "total_mobs_added_per_player",
    "simultaneous_mobs_added_per_player",
    "ticks_between_spawn",
    "spawn_potentials",
    "loot_tables_to_eject",
    "items_to_drop_when_ominous",
];

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    let names = match str_at(c, "id") {
        Some("minecraft:filled_map") => MAP_NAMES,
        Some("minecraft:white_banner") => OMINOUS_BANNER,
        _ => return Ok(()),
    };
    child(c, "components", |m| {
        let key = str_at(m, "minecraft:custom_name").and_then(translate_key);
        if key.is_some_and(|k| names.split_whitespace().any(|n| n == k)) {
            rename_key(m, "minecraft:custom_name", "minecraft:item_name");
        }
        Ok(())
    })
}

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn block_entity(c: &mut NbtCompound) -> Result<(), FixError> {
    match str_at(c, "id") {
        Some("minecraft:banner") => banner(c),
        Some("minecraft:trial_spawner") => spawner(c),
        _ => {}
    }
    Ok(())
}

fn banner(c: &mut NbtCompound) {
    let name = str_at(c, "CustomName");
    if name.and_then(translate_key).as_deref() != Some(OMINOUS_BANNER) {
        return;
    }
    let name = text_tag(name.unwrap_or_default());
    let components = compound([
        ("minecraft:item_name", name),
        ("minecraft:hide_additional_tooltip", compound([])),
    ]);
    c.insert("components", components);
    c.remove("CustomName");
}

fn spawner(c: &mut NbtCompound) {
    let mut config = NbtCompound::new();
    for key in SPAWNER_KEYS {
        if let Some(value) = c.remove(key) {
            config.insert(*key, value);
        }
    }
    if config.iter().next().is_some() {
        c.insert("normal_config", Nbt::Compound(config));
    }
}
