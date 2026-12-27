//! Everything the instance knows about items.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::{ContainerFormat, Instrument, ItemTable, RecipeEdits, Recipes, TradeBook};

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
    /// The `instrument` registry, by name.
    pub instruments: BTreeMap<String, Instrument>,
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
