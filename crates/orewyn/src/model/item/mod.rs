//! Item stacks, what the instance knows about each item, and the screens that show them
//! ([ADR-0174](../../../../docs/adr/ADR-0174-the-item-stack.md)).

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::wire::{Nbt, NbtCompound, encode_to_vec};

mod anvil;
mod book;
mod brewing;
// Only the kernel reads it.
#[cfg(feature = "instance")]
mod bundle;
#[cfg(feature = "instance")]
pub(crate) use bundle::Bundle;
mod container;
mod gateway;
// Only the kernel reads it.
#[cfg(feature = "instance")]
mod entity;
#[cfg(feature = "instance")]
pub(crate) use entity::{CustomName, ItemEntity, SummonData};
mod food;
mod gear;
mod hive;
mod kept;
mod kind;
mod maps;
mod ops;
mod parts;
mod recipe;
mod spawner;
mod station;
mod tool;
mod trade;
mod window;
mod wire;

pub use anvil::{AnvilFacts, AnvilFormat, Forged, Reforge, Rename};
pub use book::{
    Book, BookCategory, BookKind, BookRecipe, BookSettings, BookUpdate, Heat, Look, PlaceRecipe,
    RecipeBook,
};
pub use brewing::{Brewing, BrewingRecipe, PotionIngredient};
pub use container::{
    BeaconData, BrewingTimes, ContainerData, ContainerFormat, CookingSlot, FurnaceTimes,
};
pub use food::Food;
pub use gateway::{GatewayData, GatewayFormat};
pub use gear::{DROP_CHANCE, GEAR_SLOTS, Gear, GearFormat, KEPT_CHANCE, Mount, index_of, slot_for};
pub use hive::{HiveFormat, Occupant};
pub use kept::KeptFormat;
pub use kind::{Equip, ItemKind, Song};
pub use maps::{MapChange, Maps, NewMap};
pub use ops::{Carried, InventoryOp, SlotStacks, SlotWrite};
pub use parts::{LoadedProjectile, PlacedBlock, PotionContents};
pub use recipe::{Cooking, CookingKind, Grids, Ingredient, Recipes, Shaped, Shapeless, Smithing};
pub use spawner::{SpawnEntry, SpawnerFormat, SpawnerSettings};
pub use station::{Cut, Grinding, Made, RecipeEdits, SpecialRecipe, Weaving};
pub use tool::{Tool, ToolRule};
pub use trade::{Merchant, Offer, Trade, TradeBook, TradeFormat, TradeSet, is_cost};
pub use window::{
    ClickMode, CrafterScreen, EnchantingScreen, MerchantScreen, SlotClick, Stonecutter, Timers,
    Window,
};
pub use wire::read_items;

/// The slots of a campfire.
pub const CAMPFIRE_SLOTS: usize = 4;

/// The most bytes of component data that one stack keeps.
pub const MAX_COMPONENT_BYTES: usize = 32 * 1024;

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
        if components.iter().next().is_some() {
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

/// Every item of the data.
#[derive(Debug, Clone, Default)]
pub struct ItemTable {
    by_name: BTreeMap<String, Arc<ItemKind>>,
    by_id: BTreeMap<i32, Arc<ItemKind>>,
}

impl ItemTable {
    /// A table of these items.
    #[must_use]
    pub fn new(items: impl IntoIterator<Item = ItemKind>) -> Self {
        let mut table = Self::default();
        for item in items {
            let item = Arc::new(item);
            table.by_id.insert(item.id, Arc::clone(&item));
            table.by_name.insert(item.name.clone(), item);
        }
        table
    }

    /// The item of a name; `minecraft:` may be left out.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Arc<ItemKind>> {
        if name.contains(':') {
            self.by_name.get(name)
        } else {
            self.by_name.get(&format!("minecraft:{name}"))
        }
    }

    /// The registry IDs of all the items.
    #[cfg(feature = "instance")]
    pub(crate) fn ids(&self) -> impl Iterator<Item = i32> + '_ {
        self.by_id.keys().copied()
    }

    /// The item with a registry ID.
    #[must_use]
    pub fn by_id(&self, id: i32) -> Option<&Arc<ItemKind>> {
        self.by_id.get(&id)
    }

    /// Whether the table has no item.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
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
    /// The painting variants that a placed painting can have, in name order.
    pub paintings: Vec<PaintingKind>,
    /// How block entities keep items; `None` where no storage does.
    pub format: Option<Arc<dyn ContainerFormat>>,
    /// What the pick key gives for a block, by block name. A block that is not here gives
    /// nothing.
    pub picks: BTreeMap<String, Pick>,
    /// What villagers offer.
    pub trades: TradeBook,
}

/// What the pick key gives for one block: as in vanilla.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pick {
    /// The item, such as `minecraft:wheat_seeds` for wheat.
    pub item: String,
    /// The properties of the block state that the item keeps in its `block_state` component,
    /// each with the value that a plain item has.
    pub keeps: Vec<(String, String)>,
}

impl std::fmt::Debug for ItemData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ItemData")
            .field("items", &self.table.by_id.len())
            .finish_non_exhaustive()
    }
}
