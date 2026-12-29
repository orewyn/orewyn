//! How a block entity keeps its items: a seam, so that the kernel reads no NBT.

mod times;

use orewyn_shared::world::behaviour::{ItemEdit, ItemFacts};
use std::collections::BTreeMap;

use super::{
    CAMPFIRE_SLOTS, InstrumentRef, ItemModifier, ItemReach, ItemStack, ItemTable, LoadedProjectile,
    PlacedBlock, PotionContents,
};
use crate::model::text::Reader;
pub use times::{BrewingTimes, CookingSlot, FurnaceTimes};

/// What a container block entity holds.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ContainerData {
    /// The stacks by slot.
    pub items: Vec<(u8, ItemStack)>,
    /// The timers of a furnace; zero for other containers.
    pub furnace: FurnaceTimes,
    /// The timers of a brewing stand; zero for other containers.
    pub brewing: BrewingTimes,
    /// How often a furnace has done each recipe since its experience was last paid.
    pub recipes_used: BTreeMap<String, u32>,
    /// The places of a campfire; all zero for other containers.
    pub campfire: [CookingSlot; CAMPFIRE_SLOTS],
    /// The disabled slots of a crafter, one bit for each; zero for other containers.
    pub disabled: u16,
    /// What a beacon keeps; `None` for every other block.
    pub beacon: Option<BeaconData>,
    /// The ticks that a jukebox has played its disc; `None` while it is silent.
    pub song_ticks: Option<u32>,
    /// The page at which the book of a lectern lies open, from 0.
    pub page: i32,
}

/// The powers of a beacon and the levels of its pyramid.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BeaconData {
    /// The complete layers of the pyramid, 0 to 4.
    pub levels: u8,
    /// The first power.
    pub primary: Option<crate::model::Effect>,
    /// The second power, of a full pyramid.
    pub secondary: Option<crate::model::Effect>,
}

/// Reads and writes the NBT of a container block entity.
pub trait ContainerFormat:
    core::fmt::Debug
    + Send
    + Sync
    + crate::model::TestFormat
    + crate::model::StructureBlockFormat
    + crate::model::SignFormat
    + super::KeptFormat
    + super::GearFormat
    + super::TradeFormat
    + super::HiveFormat
    + super::ShoulderFormat
    + super::SpawnerFormat
    + crate::model::GatewayFormat
    + super::AnvilFormat
    + crate::model::AppearanceFormat
    + crate::model::DisplayFormat
    + crate::model::JigsawBlockFormat
    + super::DataFormat
{
    /// One stack from its network NBT compound, as an entity keeps it. `None` for no stack
    /// or an item that the table does not have.
    fn read_stack(&self, table: &ItemTable, nbt: &[u8]) -> Option<ItemStack>;

    /// The items inside an item with these components (of a shulker box, a bundle or a loaded
    /// crossbow), and its components without them. `None` for an item that holds none.
    /// Copies that a shot makes for free are not among them.
    fn contents(&self, table: &ItemTable, components: &[u8]) -> Option<(Vec<u8>, Vec<ItemStack>)>;

    /// An armour stand with `stack` in `slot` of its equipment, or with the slot emptied:
    /// the stack and, unless `nbt` is empty, the entity. `None` where the stand keeps the
    /// slot shut to a hand and `by_hand` is set.
    fn dress_stand(
        &self,
        nbt: &[u8],
        slot: usize,
        stack: Option<&ItemStack>,
        by_hand: bool,
    ) -> Option<(Vec<u8>, Vec<u8>)>;

    /// An item frame with `stack` in it, turned by `turn` eighths: the stack and, unless
    /// `nbt` is empty, the entity.
    fn fill_frame(
        &self,
        nbt: &[u8],
        stack: Option<&ItemStack>,
        turn: u8,
    ) -> Option<(Vec<u8>, Vec<u8>)>;

    /// What a block entity holds. An item that the table does not have is left out.
    fn read(&self, table: &ItemTable, nbt: &[u8]) -> ContainerData;

    /// A block entity from outside in the stored form, without its position keys.
    ///
    /// # Errors
    ///
    /// The bytes are no NBT compound, or name no type in `id`.
    fn check(&self, nbt: &[u8]) -> Result<Vec<u8>, String>;

    /// The loot that a block entity has still to be filled with: the loot table, the loot
    /// seed, and the block entity without the two. `None` if it names no table.
    fn take_loot(&self, nbt: &[u8]) -> Option<(String, i64, Vec<u8>)>;

    /// One stack that a loot table gave; `components` is a JSON object in the form of
    /// vanilla's codecs. `None` for an item that the table does not have.
    fn loot_stack(
        &self,
        table: &ItemTable,
        item: &str,
        count: i32,
        components: &str,
    ) -> Option<ItemStack>;

    /// A book and quill with `pages`; with a title and an author, the written book that
    /// signing it makes. `None` if the table has no written book.
    fn edit_book(
        &self,
        table: &ItemTable,
        book: &ItemStack,
        pages: &[String],
        signed: Option<(&str, &str)>,
    ) -> Option<ItemStack>;

    /// The components of a written book that still has to be resolved, with its pages filled
    /// in and marked as resolved; `None` for any other item.
    fn resolve_book(&self, components: &[u8], reader: &mut dyn Reader) -> Option<Vec<u8>>;

    /// How many pages the written book or book and quill of these components has.
    fn pages(&self, components: &[u8]) -> usize;

    /// The slot of a chiseled bookshelf that a book last went into or out of, plus one; 0
    /// before the first.
    fn last_slot(&self, nbt: &[u8]) -> u8;

    /// The four sherds and bricks of the block entity of a decorated pot, by item name.
    fn sherds(&self, nbt: &[u8]) -> Vec<String>;

    /// The output that the block entity of a comparator stores; 0 without one.
    fn comparator_output(&self, nbt: &[u8]) -> u8;

    /// The block entity of a comparator, `old`, with its output set.
    fn with_comparator_output(&self, old: &[u8], output: u8) -> Vec<u8>;

    /// The data tag that a command writes, such as `{Lock:"key"}`, in the stored form.
    ///
    /// # Errors
    ///
    /// The text is not one NBT compound, or is over the limits of NBT from the network.
    fn data_from_text(&self, text: &str) -> Result<Vec<u8>, String>;

    /// The block entity of a type that holds the data of a command and nothing else.
    fn with_data(&self, block_entity: &str, data: &[u8]) -> Vec<u8>;

    /// Whether a block entity holds all that the data of a command's filter names.
    fn holds_data(&self, block_entity: &[u8], data: &[u8]) -> bool;

    /// A stack's changed components as JSON in vanilla's form, as a loot table reads a tool.
    fn components_json(&self, stack: &ItemStack) -> String;

    /// A JSON object of components, such as an item report's, as NBT.
    fn json_components(&self, json: &str) -> Option<super::NbtCompound>;

    /// The block entity with new contents. Every other key of `old` is kept.
    fn write(&self, old: &[u8], block_entity: &str, data: &ContainerData) -> Vec<u8>;

    /// What the components of a crossbow say that it is loaded with.
    fn loaded(&self, components: &[u8]) -> Option<LoadedProjectile>;

    /// The components of a crossbow with `projectile` loaded, or with nothing loaded.
    fn load(&self, components: &[u8], projectile: Option<&LoadedProjectile>) -> Vec<u8>;

    /// Checks component data from outside: empty, or one network NBT compound.
    ///
    /// # Errors
    ///
    /// The bytes are anything else.
    fn check_components(&self, components: &[u8]) -> Result<(), String>;

    /// The components of the item that keeps what a broken block entity held: its items and
    /// its custom name. Empty if there is neither.
    fn to_item(&self, table: &ItemTable, nbt: &[u8]) -> Vec<u8>;

    /// The components of the item that the pick key gives: the properties of the state that
    /// the item keeps, what the block entity `nbt` (empty for none) always gives its item, and
    /// with `data` everything else it holds. Empty if there is nothing.
    fn picked(&self, table: &ItemTable, nbt: &[u8], keeps: &[(&str, &str)], data: bool) -> Vec<u8>;

    /// `stack` with the enchantments of `levels`, each by its ID; a book becomes an
    /// enchanted book, which stores them. `None` if the table has no such book.
    fn enchant(
        &self,
        table: &ItemTable,
        stack: &ItemStack,
        levels: &[(String, i32)],
    ) -> Option<ItemStack>;

    /// The flight duration and the number of stars of a firework rocket with these
    /// components.
    fn fireworks(&self, components: &[u8]) -> (u8, usize);

    /// The enchantments of an item with these components, by ID with their levels.
    /// What an enchanted book stores is not among them.
    fn enchantments(&self, components: &[u8]) -> Vec<(String, i32)>;

    /// What these components say about the reach of an attack.
    fn reach(&self, components: &[u8]) -> ItemReach;
    /// The `attribute_modifiers` that `components` set over the item's, if they set any.
    fn attribute_modifiers(&self, components: &[u8]) -> Option<Vec<ItemModifier>>;
    /// The potion components of an item with these components.
    fn potion(&self, components: &[u8]) -> PotionContents;

    /// The `instrument` component of an item with these components, if it has its own.
    fn instrument(&self, components: &[u8]) -> Option<InstrumentRef>;

    /// Whether an item with these components carries a map: it has a `map_id`.
    fn mapped(&self, components: &[u8]) -> bool;

    /// The world and block of the lodestone that a tracked compass with these components
    /// points at.
    fn lodestone(&self, components: &[u8]) -> Option<(String, [i32; 3])>;

    /// Whether an item with these components has an enchantment.
    fn enchanted(&self, components: &[u8]) -> bool;

    /// The block entity `old` of a block just placed, with what the item's components keep;
    /// `None` if they keep nothing.
    fn filled_by_item(
        &self,
        table: &ItemTable,
        old: &[u8],
        block: &PlacedBlock<'_>,
        components: &[u8],
    ) -> Option<Vec<u8>>;

    /// What a cauldron asks of an item with these components.
    fn facts(&self, components: &[u8]) -> ItemFacts;

    /// The components of an item after `edit`.
    fn edited(&self, components: &[u8], edit: &ItemEdit) -> Vec<u8>;

    /// The block state properties that an item with these components places.
    fn kept_state(&self, components: &[u8]) -> Vec<(String, String)>;
}
