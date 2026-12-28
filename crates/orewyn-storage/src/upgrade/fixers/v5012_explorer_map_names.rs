//! Some explorer map items are renamed.

use crate::storage::upgrade::block_entities::rename;
use crate::storage::upgrade::fixer::Fixer;

pub(crate) const FIXER: Fixer = Fixer {
    item: Some(|c| rename::item(c, TABLE)),
    ..Fixer::new(5012, "explorer map item names")
};

const TABLE: &[(&str, &str)] = &[
    (
        "minecraft:ocean_explorer_map",
        "minecraft:ocean_monument_map",
    ),
    ("minecraft:swamp_explorer_map", "minecraft:swamp_hut_map"),
    (
        "minecraft:trial_explorer_map",
        "minecraft:buried_trial_chambers_map",
    ),
    (
        "minecraft:woodland_explorer_map",
        "minecraft:woodland_mansion_map",
    ),
    (
        "minecraft:jungle_explorer_map",
        "minecraft:jungle_pyramid_map",
    ),
];
