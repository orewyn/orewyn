//! Item stacks, what the instance knows about each item, and the screens that show them
//! ([ADR-0174](../../../../docs/adr/ADR-0174-the-item-stack.md)).

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::wire::encode_to_vec;

/// What the value of a component is stored as.
pub use crate::wire::{Nbt, NbtCompound};

mod anvil;
mod book;
mod brewing;
mod limits;
// Only the kernel reads it.
#[cfg(feature = "instance")]
mod bundle;
mod component_rules;
#[cfg(feature = "instance")]
pub use bundle::Bundle;
pub use component_rules::{ComponentRefusal, ComponentRules};
mod container;
mod data_format;
// Only the kernel reads it.
#[cfg(feature = "instance")]
mod entity;
mod files;
#[cfg(feature = "instance")]
pub use entity::{CustomName, ItemEntity, SummonData};
#[cfg(feature = "instance")]
mod stored;
#[cfg(feature = "instance")]
pub use stored::{flag_nbt, has_flag, stored_int};
mod gear;
mod hive;
mod kept;
mod kind;
mod kinetic;
mod maps;
mod modifier;
mod ops;
mod parts;
mod pick;
#[cfg(feature = "instance")]
mod predicate;
#[cfg(feature = "instance")]
pub use predicate::{ItemPredicate, ItemView, PredicateData};
mod reach;
mod recipe;
mod resists;
mod shoulder;
mod spawner;
mod station;
mod table;
mod tool;
mod trade;
mod window;
mod wire;
#[cfg(feature = "instance")]
mod written;

pub use anvil::{AnvilFacts, AnvilFormat, Forged, Reforge, Rename};
pub use book::{
    Book, BookCategory, BookKind, BookRecipe, BookSettings, BookUpdate, Heat, Look, PlaceRecipe,
    RecipeBook,
};
pub use brewing::{Brewing, BrewingRecipe, PotionIngredient};
pub use container::{
    BeaconData, BrewingTimes, ContainerData, ContainerFormat, CookingSlot, FurnaceTimes,
};
pub use data_format::DataFormat;
pub use files::{ItemFiles, StationFiles, TradeFiles, TradeSetFile};
pub use gear::{DROP_CHANCE, GEAR_SLOTS, Gear, GearFormat, KEPT_CHANCE, Mount, index_of, slot_for};
pub use hive::{HiveFormat, Occupant};
pub use kept::KeptFormat;
pub use kind::{Equip, Instrument, ItemKind, Song};
pub use kinetic::{Kinetic, KineticCondition};
pub use limits::keeps_components;
pub use maps::{MapChange, MapStore, MapTarget, Maps, NewMap};
pub use modifier::ItemModifier;
pub use ops::{Carried, InventoryOp, SlotStacks, SlotWrite};
pub use orewyn_shared::world::Food;
pub use parts::{InstrumentRef, LoadedProjectile, PlacedBlock, PotionContents};
pub use pick::Pick;
pub use reach::{AttackRange, ItemReach};
pub use recipe::{Cooking, CookingKind, Grids, Ingredient, Recipes, Shaped, Shapeless, Smithing};
pub use resists::Resists;
pub use shoulder::ShoulderFormat;
pub use spawner::{SpawnEntry, SpawnerFormat, SpawnerSettings};
pub use station::{Cut, Grinding, Made, RecipeEdits, SpecialRecipe, Weaving};
pub use table::ItemTable;
pub use tool::{Tool, ToolRule};
pub use trade::{Merchant, Offer, Trade, TradeBook, TradeFormat, TradeSet, is_cost};
pub use window::{
    ClickMode, CrafterScreen, EnchantingScreen, MerchantScreen, MountWindow, SlotClick,
    Stonecutter, Timers, Window,
};
pub use wire::read_items;

/// The slots of a campfire.
pub const CAMPFIRE_SLOTS: usize = 4;

/// The most bytes of component data that one stack keeps.
pub const MAX_COMPONENT_BYTES: usize = 32 * 1024;

/// The most compounds and lists inside one another in the components of a stack that comes from
/// a client, a plugin or a command. Saving a stack wraps it in more, and what is saved is read
/// back only within [`NBT_MAX_DEPTH`](crate::wire::NBT_MAX_DEPTH), so this leaves half of it.
pub const MAX_COMPONENT_DEPTH: usize = 256;

/// Some items. An empty slot is `None`, never a stack of 0.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ItemStack {
    /// The item.
    pub kind: Arc<ItemKind>,
    /// How many, 1 to the item's limit.
    pub count: u8,
    /// The `damage` component.
    pub damage: u32,
    /// Every other changed component, as a network NBT compound; empty for none. The instance
    /// keeps it and does not read it.
    pub components: Arc<[u8]>,
}

impl Eq for ItemStack {}

impl ItemStack {
    /// The compound of the stack, as vanilla saves it and reads it in a dialog.
    #[must_use]
    pub fn to_nbt(&self) -> NbtCompound {
        let mut c = NbtCompound::new()
            .with("id", Nbt::String(self.kind.name.clone()))
            .with("count", Nbt::Int(self.count.into()));
        let mut input = &*self.components;
        let mut components = if input.is_empty() {
            NbtCompound::new()
        } else {
            NbtCompound::decode_stored(&mut input).unwrap_or_else(|e| {
                tracing::error!(
                    minecraft.item.id = self.kind.name,
                    exception.message = %e,
                    "bad item components"
                );
                NbtCompound::new()
            })
        };
        if self.damage > 0 {
            let damage = i32::try_from(self.damage).unwrap_or(i32::MAX);
            components.insert("minecraft:damage", Nbt::Int(damage));
        }
        if !components.is_empty() {
            c.insert("components", Nbt::Compound(components));
        }
        c
    }

    /// The network NBT of [`Self::to_nbt`].
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        encode_to_vec(&self.to_nbt())
    }

    /// `count` of an item without changed components. The count is cut to the item's limit,
    /// and `None` for a count of 0.
    #[must_use]
    pub fn new(kind: &Arc<ItemKind>, count: u8) -> Option<Self> {
        (count > 0).then(|| Self {
            kind: Arc::clone(kind),
            count: count.min(kind.max_stack),
            damage: 0,
            components: Arc::from([]),
        })
    }

    /// Whether the two can share a slot.
    #[must_use]
    pub fn same_as(&self, other: &Self) -> bool {
        self.kind.id == other.kind.id
            && self.damage == other.damage
            && self.components == other.components
    }

    /// The same stack with another count; `None` for 0.
    #[must_use]
    pub fn with_count(&self, count: u8) -> Option<Self> {
        (count > 0).then(|| Self {
            count,
            ..self.clone()
        })
    }
}

/// A painting variant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaintingKind {
    /// Its name, such as `minecraft:kebab`.
    pub name: Arc<str>,
    /// In blocks.
    pub width: u8,
    /// In blocks.
    pub height: u8,
    /// Whether an item that names no variant can hang it.
    pub placeable: bool,
}

/// Everything the instance knows about items.
#[derive(Clone, Default)]
pub struct ItemData {
    /// The items.
    pub table: ItemTable,
    /// The recipes.
    pub recipes: Recipes,
    /// Where plugins change the recipes; `None` where they cannot.
    pub edits: Option<Arc<dyn RecipeEdits>>,
    /// Every painting variant, in name order.
    pub paintings: Vec<PaintingKind>,
    /// How block entities keep items; `None` where no storage does.
    pub format: Option<Arc<dyn ContainerFormat>>,
    /// What the pick key gives for a block, by block name. A block that is not here gives
    /// nothing.
    pub picks: BTreeMap<String, Pick>,
    /// What villagers offer.
    pub trades: TradeBook,
    /// The `instrument` registry, by name.
    pub instruments: BTreeMap<String, Instrument>,
}

impl std::fmt::Debug for ItemData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ItemData")
            .field("items", &self.table.len())
            .finish_non_exhaustive()
    }
}
