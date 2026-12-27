//! What a client knows of a loom: what its slots take, its patterns and its limit of layers.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::stack::{components, entries};
use crate::model::item::{Ingredient, ItemStack, Weaving};

const PATTERNS: &str = "minecraft:banner_patterns";
/// The most layers that a loom puts on a banner.
const LAYERS: usize = 6;

/// The loom.
#[derive(Debug, Default)]
pub struct Loom {
    /// The items of the tag `banners`.
    pub banners: Ingredient,
    /// The items of the tag `loom_dyes`.
    pub dyes: Ingredient,
    /// The patterns that need no pattern item, in the order of their tag.
    pub free: Vec<Arc<str>>,
    /// The patterns of each pattern item, by item ID.
    pub items: BTreeMap<i32, Vec<Arc<str>>>,
}

impl Weaving for Loom {
    fn takes(&self, place: usize, stack: &ItemStack) -> bool {
        match place {
            0 => self.banners.contains(&stack.kind.id),
            1 => self.dyes.contains(&stack.kind.id) && stack.kind.dye.is_some(),
            2 => self.items.contains_key(&stack.kind.id),
            _ => false,
        }
    }

    fn patterns(&self, item: Option<&ItemStack>) -> &[Arc<str>] {
        match item {
            None => &self.free,
            Some(item) => self.items.get(&item.kind.id).map_or(&[], Vec::as_slice),
        }
    }

    fn full(&self, banner: &ItemStack) -> bool {
        entries(&components(banner), PATTERNS).len() >= LAYERS
    }
}
