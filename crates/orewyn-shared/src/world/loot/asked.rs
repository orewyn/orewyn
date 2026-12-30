//! A roll that a plugin asks for, with the facts that it gives.

use crate::world::BlockPos;
use orewyn_nbt::path::NbtPath;

use super::LootStack;

/// A file of vanilla or a data pack that a plugin names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Named {
    /// A predicate.
    Predicate,
    /// An item modifier.
    Modifier,
    /// A number provider of whole numbers: the name is a name or a written JSON value.
    IntProvider,
    /// A number provider of floats, named or written as for [`Self::IntProvider`].
    FloatProvider,
}

/// What a number provider reads of the running world.
#[derive(Clone, Copy)]
pub struct AskedReads<'a> {
    /// The score holder of the entity that the number is for.
    pub holder: Option<&'a str>,
    /// The score of a holder in an objective, if it has one.
    pub score: &'a dyn Fn(&str, &str) -> Option<i32>,
    /// The number that the path selects in a command storage, if it selects one number.
    pub storage: &'a dyn Fn(&str, &NbtPath) -> Option<StoredNumber>,
    /// What the environment attributes come from.
    pub environment: AskedEnvironment<'a>,
}

impl core::fmt::Debug for AskedReads<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("AskedReads")
            .field("holder", &self.holder)
            .field("environment", &self.environment)
            .finish_non_exhaustive()
    }
}

/// A number tag of command storage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StoredNumber {
    /// A byte, short, int or long.
    Whole(i64),
    /// A float.
    Single(f32),
    /// A double.
    Double(f64),
}

/// The state of a world that its environment attributes depend on.
#[derive(Debug, Clone, Copy, Default)]
pub struct AskedEnvironment<'a> {
    /// The ID of the dimension type of the world.
    pub dimension: &'a str,
    /// The total ticks of the clock of the world.
    pub time: u64,
    /// The rain level, from 0 to 1.
    pub rain: f32,
    /// The thunder level, from 0 to 1, without the rain level in it.
    pub thunder: f32,
    /// Where the number is asked, if the caller says where.
    pub at: Option<AskedOrigin<'a>>,
}

/// The place that a positional environment attribute is read at.
#[derive(Clone, Copy)]
pub struct AskedOrigin<'a> {
    /// The block that holds the place.
    pub block: BlockPos,
    /// The biome of the cell that starts at a block, before vanilla's zoom. It is `None` if
    /// its chunk is not loaded.
    pub cell_biome: &'a dyn Fn(BlockPos) -> Option<alloc::string::String>,
    /// The seed of the world, which the zoom draws from.
    pub world_seed: i64,
}

impl core::fmt::Debug for AskedOrigin<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("AskedOrigin")
            .field("block", &self.block)
            .finish_non_exhaustive()
    }
}

/// A block near where a roll happens.
#[derive(Debug, Clone)]
pub struct AskedBlock<'a> {
    /// Its offset in blocks.
    pub offset: BlockPos,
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

/// Computes number providers.
pub trait NumberBook {
    /// The whole number of the provider `loot.table` in the context of `loot`.
    ///
    /// # Errors
    /// When there is no such provider, it cannot be read, or vanilla's arithmetic fails.
    fn int(&self, loot: AskedLoot<'_>, reads: AskedReads<'_>) -> Result<i32, super::Refused>;

    /// The float of the provider `loot.table`, as [`Self::int`].
    ///
    /// # Errors
    /// As [`Self::int`], and when the value is not finite.
    fn float(&self, loot: AskedLoot<'_>, reads: AskedReads<'_>) -> Result<f32, super::Refused>;
}
