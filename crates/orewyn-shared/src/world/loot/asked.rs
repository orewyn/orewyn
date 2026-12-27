//! A roll that a plugin asks for, with the facts that it gives.

use super::LootStack;

/// A file of vanilla or a data pack that a plugin names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Named {
    /// A predicate.
    Predicate,
    /// An item modifier.
    Modifier,
}

/// A block near where a roll happens.
#[derive(Debug, Clone)]
pub struct AskedBlock<'a> {
    /// Its offset in blocks.
    pub offset: [i32; 3],
    /// The block, such as `minecraft:wheat`.
    pub block: &'a str,
    /// Its properties.
    pub properties: alloc::vec::Vec<(&'a str, &'a str)>,
}

/// A mob that a plugin names for a roll.
#[derive(Debug, Clone, Copy)]
pub struct AskedMob<'a> {
    /// Its type, such as `minecraft:sheep`.
    pub entity: &'a str,
    /// Whether it burns.
    pub on_fire: bool,
    /// Whether a sheep is sheared.
    pub sheared: bool,
    /// The colour of a sheep.
    pub color: Option<&'a str>,
    /// The size of a slime or magma cube.
    pub size: Option<i32>,
}

/// A roll that a plugin asks for, with the facts that it gives.
#[derive(Debug, Clone, Copy)]
pub struct AskedLoot<'a> {
    /// The table that is rolled.
    pub table: &'a str,
    /// The world of the roll.
    pub world: &'a str,
    /// The seed of that world, which seeds the table's random sequence.
    pub world_seed: i64,
    /// The plugin that asks, which draws from random sequences of its own.
    pub plugin: &'a str,
    /// The loot seed. The seed 0 draws from the table's random sequence.
    pub seed: i64,
    /// The broken block with its property names and values.
    pub block: Option<(&'a str, &'a [(&'a str, &'a str)])>,
    /// The tool.
    pub tool: Option<&'a LootStack>,
    /// The mob that died.
    pub mob: Option<AskedMob<'a>>,
    /// The type of what killed it. A `minecraft:player` holds the tool.
    pub killer: Option<&'a str>,
    /// The type of what hit, when it is not the killer.
    pub direct: Option<&'a str>,
    /// The damage type of the last blow.
    pub damage: Option<&'a str>,
    /// Whether a player broke, killed or opened it.
    pub by_player: bool,
    /// The looter's luck.
    pub luck: f32,
    /// The radius of the explosion that took the block.
    pub explosion_radius: Option<f32>,
    /// The biome where the loot comes from.
    pub biome: Option<&'a str>,
    /// The blocks that the roll can ask about, by their offset from where it happens.
    pub around: &'a [AskedBlock<'a>],
}
