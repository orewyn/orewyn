//! Item stacks, what the instance knows about each item, and the screens that show them
//! ([ADR 0245](../../../../docs/adr/0245-the-item-stack.md)).

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

mod book;
mod container;
mod food;
mod maps;
mod ops;
mod potion;
mod recipe;
mod station;
mod tool;
mod window;

pub use book::{
    Book, BookCategory, BookKind, BookRecipe, BookSettings, BookUpdate, Heat, Look, PlaceRecipe,
    RecipeBook,
};
pub use container::{
    ContainerData, ContainerFormat, CookingSlot, FurnaceTimes, LoadedProjectile, PlacedBlock,
};
pub use food::Food;
pub use maps::{MapChange, Maps, NewMap};
pub use ops::{Carried, InventoryOp, SlotStacks, SlotWrite};
pub use potion::PotionContents;
pub use recipe::{Cooking, CookingKind, Grids, Ingredient, Recipes, Shaped, Shapeless, Smithing};
pub use station::{Cut, Made, RecipeEdits, SpecialRecipe};
pub use tool::{Tool, ToolRule};
pub use window::{ClickMode, CrafterScreen, EnchantingScreen, SlotClick, Stonecutter, Window};

/// The slots of a campfire.
pub const CAMPFIRE_SLOTS: usize = 4;

/// The most bytes of component data that one stack keeps.
pub const MAX_COMPONENT_BYTES: usize = 32 * 1024;

/// Where an item can be worn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[allow(missing_docs, reason = "the names are the slots")]
pub enum Equip {
    Head,
    Chest,
    Legs,
    Feet,
    OffHand,
}

/// One item of the vanilla registry, with the defaults of its components.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ItemKind {
    /// `minecraft:stick`.
    pub name: String,
    /// The ID in the item registry.
    pub id: i32,
    /// The most in one stack, 1 to 99.
    pub max_stack: u8,
    /// The durability; 0 for an item that takes no damage.
    pub max_damage: u32,
    /// Where it is worn.
    pub equip: Option<Equip>,
    /// Whether a right click puts it on: the `swappable` field of the `equippable` component.
    #[serde(default)]
    pub swappable: bool,
    /// Who wears it can glide: the `glider` component.
    #[serde(default)]
    pub glider: bool,
    /// How it mines.
    pub tool: Option<Tool>,
    /// How long it burns in a furnace, in ticks; 0 for no fuel.
    pub fuel: u32,
    /// The chance in percent that a composter gains a layer from it; 0 for an item that does
    /// not compost.
    #[serde(default)]
    pub compost: u8,
    /// The `dye` component: the colour, numbered as vanilla's `DyeColor`.
    #[serde(default)]
    pub dye: Option<u8>,
    /// The `provides_trim_material` component: the trim that it gives at a smithing table.
    #[serde(default)]
    pub trim_material: Option<String>,
    /// The `food` component.
    #[serde(default)]
    pub food: Option<Food>,
    /// What is left in the slot after it is used in crafting or as fuel.
    pub remainder: Option<String>,
}

impl ItemKind {
    /// An item with no special component.
    #[must_use]
    pub fn plain(name: impl Into<String>, id: i32, max_stack: u8) -> Self {
        Self {
            name: name.into(),
            id,
            max_stack,
            max_damage: 0,
            equip: None,
            swappable: false,
            glider: false,
            tool: None,
            fuel: 0,
            compost: 0,
            dye: None,
            trim_material: None,
            food: None,
            remainder: None,
        }
    }
}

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
}

/// What the pick key gives for one block: vanilla's `getCloneItemStack`.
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
