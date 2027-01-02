//! The sections of the file. Only this module can make one, so the list is whole.

use std::marker::PhantomData;

use orewyn_datapack::VanillaFiles;
use orewyn_model::model::{NetworkData, RegistryReport};
use orewyn_shared::world::BlockRegistry;

use crate::model::item::ItemFiles;
use orewyn_shared::world::paths::PathReport;

use crate::vanilla::blocks::BlockBiomes;
use crate::vanilla::light::LightProps;
use crate::vanilla::loot::LootFiles;
use crate::vanilla::physics::CollisionReport;
use crate::vanilla::reports::{BehaviourTable, PickTable};
use crate::vanilla::spawning::SpawnFiles;
use crate::vanilla::worldgen::features::StateRegistry;

/// A section that holds a `T`.
pub(crate) struct Section<T> {
    pub(super) name: &'static str,
    table: PhantomData<fn() -> T>,
}

macro_rules! sections {
    ($($(#[$doc:meta])* $id:ident: $table:ty = $name:literal;)+) => {
        $($(#[$doc])* pub(crate) const $id: Section<$table> = Section {
            name: $name,
            table: PhantomData,
        };)+

        /// The type of each section.
        #[cfg(test)]
        pub(super) fn types() -> Vec<&'static str> {
            vec![$(std::any::type_name::<$table>()),+]
        }
    };
}

sections! {
    /// The block states of `reports/blocks.json`.
    BLOCKS: BlockRegistry = "blocks";
    /// The block states of features, with their flags, classes and block entities.
    STATES: StateRegistry = "states";
    /// What items and paintings take from the vanilla files.
    ITEMS: ItemFiles = "items";
    /// What the blocks take from `reports/behaviour.json`.
    BEHAVIOUR: BehaviourTable = "behaviour";
    /// The `picks` of `reports/behaviour.json`, which the items take.
    PICKS: PickTable = "picks";
    /// The light properties of `reports/light.json`.
    LIGHT: LightProps = "light";
    /// The shapes of `reports/collision.json`.
    COLLISION: CollisionReport = "collision";
    /// What the blocks take from the biome files.
    BIOMES: BlockBiomes = "biomes";
    /// What the spawn cycle takes from `reports/spawn.json`, the biomes, variants, dimension
    /// types and structures.
    SPAWN: SpawnFiles = "spawning";
    /// The rows of `reports/path.json`.
    PATHS: PathReport = "paths";
    /// The registries and tags of `network.json`.
    NETWORK: NetworkData = "network";
    /// The registries of `reports/registries.json`.
    REPORT: RegistryReport = "registries";
    /// The files under `tags/` and `recipe/`, as compact JSON text.
    CONTENT: VanillaFiles = "content";
    /// What the loot tables are made from: the item reports, and the files of loot tables,
    /// predicates, enchantments and number providers as compact JSON text.
    LOOT: LootFiles = "loot";
}
