//! What a roll knows about its cause: vanilla's `LootParams`, as borrowed data
//! ([ADR-0126](../../../docs/adr/ADR-0126-the-loot-context-is-plain-borrowed-data.md)).

use crate::vanilla::loot::item::{Components, ItemStack};

/// A block state: the block ID and its property values.
#[derive(Clone, Copy, Debug)]
pub struct BlockState<'a> {
    /// The block, such as `minecraft:wheat`.
    pub block: &'a str,
    /// Property names with their values, such as `("age", "7")`.
    pub properties: &'a [(&'a str, &'a str)],
}

impl BlockState<'_> {
    /// The value of property `name`.
    #[must_use]
    pub fn property(&self, name: &str) -> Option<&str> {
        let found = self.properties.iter().find(|(n, _)| *n == name);
        found.map(|(_, v)| *v)
    }
}

/// The facts about an entity that loot conditions ask for. A fact left at its
/// default is false or absent.
#[derive(Clone, Copy, Debug, Default)]
pub struct Entity<'a> {
    /// The entity type, such as `minecraft:zombie`.
    pub entity_type: &'a str,
    /// Whether it is a living entity, which alone can hold enchanted items.
    pub living: bool,
    /// Whether it burns.
    pub on_fire: bool,
    /// Whether it is a baby.
    pub baby: bool,
    /// What it rides.
    pub vehicle: Option<&'a Entity<'a>>,
    /// The items it wears and holds, by slot name (`mainhand`, `head`, ...).
    pub equipment: &'a [(&'a str, &'a ItemStack)],
    /// Entity components by ID, such as `("minecraft:sheep/color", "red")`.
    pub components: &'a [(&'a str, &'a str)],
    /// Whether a sheep is sheared.
    pub sheared: Option<bool>,
    /// The size of a slime or magma cube.
    pub size: Option<i32>,
    /// Whether a fishing hook is in open water.
    pub in_open_water: Option<bool>,
    /// Whether a raider leads a patrol.
    pub captain: Option<bool>,
}

/// What a roll asks the world around its origin. Offsets are in blocks.
pub trait LootWorld {
    /// The biome ID at the offset.
    fn biome(&self, offset: [i32; 3]) -> Option<&str>;

    /// The block at the offset.
    fn block(&self, offset: [i32; 3]) -> Option<BlockState<'_>>;

    /// The components of a map to the nearest structure in the tag
    /// `destination`, which the item gets, or `None` when there is none. The
    /// default finds none, and vanilla's tables then drop the map.
    fn exploration_map(
        &self,
        destination: &str,
        decoration: &str,
        zoom: i32,
        skip_existing: bool,
    ) -> Option<Components> {
        let _ = (destination, decoration, zoom, skip_existing);
        None
    }
}

/// The parameters of one roll. Everything is optional: a condition that needs a
/// missing parameter is false, as in vanilla.
#[derive(Clone, Copy, Default)]
pub struct LootContext<'a> {
    /// The looter's luck.
    pub luck: f32,
    /// The radius of the explosion that broke the block or killed the entity.
    pub explosion_radius: Option<f32>,
    /// The tool that broke, fished or sheared.
    pub tool: Option<&'a ItemStack>,
    /// The entity that drops the loot, or that opened the container.
    pub this_entity: Option<&'a Entity<'a>>,
    /// The entity that caused the death (`attacker`).
    pub attacker: Option<&'a Entity<'a>>,
    /// The entity that hit, such as an arrow (`direct_attacker`).
    pub direct_attacker: Option<&'a Entity<'a>>,
    /// Whether a player damaged the entity recently.
    pub killed_by_player: bool,
    /// The damage type ID, when damage caused the drop.
    pub damage_type: Option<&'a str>,
    /// The broken block.
    pub block_state: Option<BlockState<'a>>,
    /// The components of the broken block entity.
    pub block_entity: Option<&'a Components>,
    /// The world at the origin of the loot; `None` when there is no origin.
    pub world: Option<&'a dyn LootWorld>,
    /// Drops the caller provides by name, such as `minecraft:sherds`.
    pub dynamic_drops: &'a [(&'a str, &'a [ItemStack])],
}
