//! Item stacks, what the instance knows about each item, and the screens that show them
//! ([ADR 0245](../../../../docs/adr/0245-the-item-stack.md)).

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

mod book;
mod container;
mod food;
mod ops;
mod recipe;
mod station;
mod window;

pub use book::{
    Book, BookCategory, BookKind, BookRecipe, BookSettings, BookUpdate, Heat, Look, PlaceRecipe,
    RecipeBook,
};
pub use container::{ContainerData, ContainerFormat, CookingSlot, FurnaceTimes, PlacedBlock};
pub use food::Food;
pub use ops::{Carried, InventoryOp, SlotStacks, SlotWrite};
pub use recipe::{Cooking, CookingKind, Ingredient, Recipes, Shaped, Shapeless};
pub use station::{Cut, Made, SpecialRecipe};
pub use window::{ClickMode, SlotClick, Stonecutter, Window};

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

/// A rule of a tool: how it mines some blocks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolRule {
    /// The blocks, with tags expanded.
    pub blocks: std::collections::BTreeSet<String>,
    /// The mining speed, if this rule sets one.
    pub speed: Option<f32>,
    /// Whether the tool harvests these blocks, if this rule says.
    pub correct: Option<bool>,
}

/// The `tool` component of an item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tool {
    /// The rules; the first that matches and sets a value wins.
    pub rules: Vec<ToolRule>,
    /// The speed where no rule sets one.
    pub default_speed: f32,
    /// The damage that breaking one block costs.
    pub damage_per_block: u32,
}

impl Tool {
    /// The speed against a block, and whether the tool is correct for its drops.
    #[must_use]
    pub fn against(&self, block: &str) -> (f32, bool) {
        let matching = || self.rules.iter().filter(|r| r.blocks.contains(block));
        (
            matching()
                .find_map(|r| r.speed)
                .unwrap_or(self.default_speed),
            matching().find_map(|r| r.correct).unwrap_or(false),
        )
    }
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
    /// The `dye` component: the colour, numbered as vanilla's `DyeColor`.
    #[serde(default)]
    pub dye: Option<u8>,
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
            dye: None,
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

/// Everything the instance knows about items.
#[derive(Clone, Default)]
pub struct ItemData {
    /// The items.
    pub table: ItemTable,
    /// The recipes.
    pub recipes: Recipes,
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
