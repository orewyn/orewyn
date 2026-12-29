//! The loot tables of the instance, as the plugin host sees them. The vanilla
//! providers implement it ([ADR-0246](../../../docs/adr/ADR-0246-plugins-edit-loot-tables-through-keyed-edits.md)).

mod asked;
pub use asked::{AskedBlock, AskedLoot, AskedMob, Named};

/// Why a call was refused, in words for the plugin author.
pub type Refused = alloc::string::String;

/// One stack of a container's loot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LootStack {
    /// The item, such as `minecraft:stick`.
    pub item: alloc::string::String,
    /// How many.
    pub count: i32,
    /// The changed components, as a JSON object in the form of vanilla's codecs.
    pub components: alloc::string::String,
}

/// The loot that a container has still to be filled with.
#[derive(Debug, Clone, Copy)]
pub struct ContainerLoot<'a> {
    /// The world of the container.
    pub world: &'a str,
    /// The seed of that world, which seeds the table's random sequence.
    pub world_seed: i64,
    /// The loot table.
    pub table: &'a str,
    /// The loot seed. The seed 0 draws from the table's random sequence.
    pub seed: i64,
    /// The luck of who opens it.
    pub luck: f32,
    /// The biome at the container.
    pub biome: Option<&'a str>,
}

/// A block that broke, for the loot it drops.
#[derive(Debug, Clone, Copy)]
pub struct BlockLoot<'a> {
    /// The world of the block.
    pub world: &'a str,
    /// The seed of that world, which seeds the table's random sequence.
    pub world_seed: i64,
    /// The block, such as `minecraft:stone`.
    pub block: &'a str,
    /// Its property names with their values.
    pub properties: &'a [(&'a str, &'a str)],
    /// What a player broke it with. `None` is for an empty hand or no player.
    pub tool: Option<&'a LootStack>,
    /// Whether a player broke it.
    pub by_player: bool,
    /// The radius of the explosion that took it, where its loot decays.
    pub explosion_radius: Option<f32>,
    /// What the block entity of the block gives an item, as a JSON object of components. The table
    /// says which of them the drop keeps.
    pub block_entity: Option<&'a str>,
}

/// The experience that breaking a block gives: `least`, and a number below each of
/// `spread`, as vanilla draws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockExperience {
    /// The fewest points.
    pub least: u32,
    /// The bounds of the two draws that are added. A bound of 1 adds nothing.
    pub spread: [u32; 2],
    /// Whether an enchantment such as silk touch takes it away.
    pub enchantable: bool,
    /// Whether only a player in survival or adventure mode gets it, so a command does not.
    pub player_only: bool,
}

/// A catch on a fishing rod, for what it brings up.
#[derive(Debug, Clone, Copy)]
pub struct FishingLoot<'a> {
    /// The table that is rolled, such as `minecraft:gameplay/fishing`.
    pub table: &'a str,
    /// The world of the bobber.
    pub world: &'a str,
    /// The seed of that world, which seeds the table's random sequence.
    pub world_seed: i64,
    /// The plugin that asks, which draws from random sequences of its own. It is `None`
    /// for the game's own catch.
    pub plugin: Option<&'a str>,
    /// The rod.
    pub tool: &'a LootStack,
    /// The luck of the rod's enchantment and of the player.
    pub luck: f32,
    /// Whether the bobber has open water around it, which treasure needs.
    pub open_water: bool,
    /// The biome at the bobber.
    pub biome: Option<&'a str>,
}

/// What dealt the last blow to a mob.
#[derive(Debug, Clone, Copy)]
pub enum Slayer<'a> {
    /// A player, with what they hold.
    Player(Option<&'a LootStack>),
    /// A mob of this type, such as `minecraft:skeleton`.
    Mob(&'a str),
}

/// A mob that died, for what it drops.
#[derive(Debug, Clone, Copy)]
pub struct EntityLoot<'a> {
    /// The world where it died.
    pub world: &'a str,
    /// The seed of that world, which seeds the table's random sequence.
    pub world_seed: i64,
    /// Its type, such as `minecraft:cow`.
    pub entity: &'a str,
    /// The colour of a sheep.
    pub color: Option<&'a str>,
    /// The variant of a type that has one, such as `warm` for a chicken.
    pub variant: Option<&'a str>,
    /// Whether a sheep is sheared.
    pub sheared: bool,
    /// The size of a slime or magma cube.
    pub size: Option<i32>,
    /// Whether it burns, which cooks its meat.
    pub on_fire: bool,
    /// What dealt the last blow. `None` for the surroundings, such as fire or a fall.
    pub killer: Option<Slayer<'a>>,
    /// The type of the entity that dealt the blow, such as `minecraft:arrow`, when it is not
    /// the killer itself.
    pub direct: Option<&'a str>,
    /// The damage type of the last blow, such as `minecraft:fall`.
    pub damage: Option<&'a str>,
    /// Whether a player hurt it shortly before it died, whatever dealt the last blow.
    pub by_player: bool,
    /// The table to roll instead of the one of `entity`. An empty name rolls none.
    pub table: Option<&'a str>,
}

/// Loot tables that plugins read, edit and roll.
///
/// Edits are kept for each plugin and keyed, so doing one again changes nothing.
pub trait LootBook:
    super::enchanting::EnchantingTable + super::anvil::AnvilBook + core::fmt::Debug + Send + Sync
{
    /// Reads the tables now, so that the first call of a plugin does not stall a tick.
    ///
    /// # Errors
    /// When the vanilla data cannot be read.
    fn load(&self) -> Result<(), Refused>;

    /// The vanilla table `table`, as JSON, without any edit.
    ///
    /// # Errors
    /// When there is no such table.
    fn vanilla(&self, table: &str) -> Result<alloc::string::String, Refused>;

    /// Adds `table`, or replaces it, with `json` in the form of vanilla's data.
    ///
    /// # Errors
    /// When the JSON is not a table that the engine can run.
    fn set(&self, plugin: &str, table: &str, json: &str) -> Result<(), Refused>;

    /// Appends the pool `json` to `table`. `name` tells the plugin's pools apart.
    ///
    /// # Errors
    /// When there is no such table, or the pool is not one the engine can run.
    fn add_pool(&self, plugin: &str, table: &str, name: &str, json: &str) -> Result<(), Refused>;

    /// The stacks of one roll with the loot seed `seed` and no context. There is one line for each:
    /// the item, a tab, the count, a tab, the components as JSON.
    ///
    /// # Errors
    /// When there is no such table.
    fn roll(&self, table: &str, seed: i64) -> Result<alloc::string::String, Refused>;

    /// The stacks of a roll that a plugin asks for.
    ///
    /// # Errors
    /// When there is no such table.
    fn roll_with(&self, loot: AskedLoot<'_>) -> Result<alloc::vec::Vec<LootStack>, Refused>;

    /// The offsets at which the predicate or item modifier `name` asks about blocks.
    ///
    /// # Errors
    /// When there is no such file.
    fn offsets(&self, what: Named, name: &str) -> Result<alloc::vec::Vec<[i32; 3]>, Refused>;

    /// Whether the predicate `loot.table` holds in the context of `loot`.
    ///
    /// # Errors
    /// When there is no such predicate.
    fn test(&self, loot: AskedLoot<'_>) -> Result<bool, Refused>;

    /// Applies the item modifier `loot.table` to each of `stacks`, in order. The answer has
    /// one stack for each, with a count of 0 where nothing is left.
    ///
    /// # Errors
    /// When there is no such item modifier.
    fn modify(
        &self,
        loot: AskedLoot<'_>,
        stacks: &[LootStack],
    ) -> Result<alloc::vec::Vec<LootStack>, Refused>;

    /// Rolls the loot of a container and spreads it over its `free` slots as
    /// vanilla does: each stack with its slot.
    ///
    /// # Errors
    /// When there is no such table.
    fn fill(
        &self,
        loot: ContainerLoot<'_>,
        free: alloc::vec::Vec<usize>,
    ) -> Result<alloc::vec::Vec<(usize, LootStack)>, Refused>;

    /// What a broken block drops. A block without a table drops nothing.
    ///
    /// # Errors
    /// When the vanilla data cannot be read.
    fn block_drops(&self, loot: BlockLoot<'_>) -> Result<alloc::vec::Vec<LootStack>, Refused>;

    /// What a mob that died drops. A type without a table drops nothing.
    ///
    /// # Errors
    /// When the vanilla data cannot be read.
    fn entity_drops(&self, loot: EntityLoot<'_>) -> Result<alloc::vec::Vec<LootStack>, Refused>;

    /// The experience that a player gets from breaking a block, if it gives any.
    fn block_experience(&self, block: &str, properties: &[(&str, &str)])
    -> Option<BlockExperience>;

    /// The stacks of an advancement's reward table, rolled from the table's random
    /// sequence in the player's world.
    ///
    /// # Errors
    /// When there is no such table.
    fn reward(
        &self,
        world: &str,
        world_seed: i64,
        table: &str,
    ) -> Result<alloc::vec::Vec<LootStack>, Refused>;

    /// What `gameplay/fishing` gives for a catch.
    ///
    /// # Errors
    /// When the vanilla data cannot be read.
    fn fishing(&self, loot: FishingLoot<'_>) -> Result<alloc::vec::Vec<LootStack>, Refused>;

    /// Drops every edit of `plugin`.
    fn forget(&self, plugin: &str);
}
