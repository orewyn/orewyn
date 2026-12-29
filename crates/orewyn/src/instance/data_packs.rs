//! The data packs of the default world's folder, which hold for the whole instance. They are
//! found once, at the start, and every reader takes its files from them.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use orewyn_datapack::{Lists, Packs};

use crate::config::Config;
use crate::storage::anvil::WorldFolder;

/// The kinds of files that the core reads.
const READ: [&str; 23] = [
    "context_float_provider",
    "context_int_provider",
    "advancement",
    "banner_pattern",
    "damage_type",
    "enchantment",
    "instrument",
    "jukebox_song",
    "painting_variant",
    "trim_material",
    "trim_pattern",
    "worldgen/biome",
    "function",
    "item_modifier",
    "loot_table",
    "predicate",
    "recipe",
    "structure",
    "tags/",
    "test_environment",
    "test_instance",
    "worldgen/processor_list",
    "worldgen/template_pool",
];

/// The packs of the world folder `world`. Without a readable `level.dat` none is read,
/// because a pack that it disables must not be.
pub(super) fn open(world: &Path) -> Arc<Packs> {
    let lists = WorldFolder::new(world).read_data_packs();
    let lists = lists.inspect_err(|e| {
        tracing::warn!(
            file.path = %world.display(),
            exception.message = %e,
            "no data pack is read, because the world's level.dat is not"
        );
    });
    let Ok(lists) = lists else {
        return Arc::default();
    };
    Arc::new(open_listed(world, &lists))
}

/// The packs of the world folder `world` as `lists` orders them.
pub(super) fn open_listed(world: &Path, lists: &Lists) -> Packs {
    let format = crate::version::DATA_PACK_FORMAT;
    let packs = Packs::open(&world.join("datapacks"), lists, format);
    packs.warn_unread(&READ);
    packs
}

/// The packs of the default world, if a folder keeps it.
pub(crate) fn of(config: &Config) -> Arc<Packs> {
    crate::instance::player_store::saved_world(config)
        .map(|world| open(&PathBuf::from(&world.path)))
        .unwrap_or_default()
}

/// The content of vanilla with a pack that has the item tag `t:things`, for the tests of
/// what a reload takes away.
#[cfg(test)]
pub(super) fn tagged_content(version: &Path) -> std::io::Result<orewyn_datapack::Content> {
    let world = tempfile::tempdir()?;
    let pack = world.path().join("datapacks/t");
    std::fs::create_dir_all(pack.join("data/t/tags/item"))?;
    std::fs::write(pack.join("pack.mcmeta"), r#"{"pack":{"description":"t"}}"#)?;
    let tag = r#"{"values":["minecraft:dirt"]}"#;
    std::fs::write(pack.join("data/t/tags/item/things.json"), tag)?;
    let packs = open_listed(world.path(), &Lists::default());
    orewyn_datapack::Content::load(version, &packs, &|_, _| true)
}
