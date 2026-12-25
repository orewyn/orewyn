//! What a loom makes, as `LoomMenu` of 26.4.1 does: one more layer on a banner, in the
//! colour of the dye.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::model::appearance::DYES;
use crate::model::item::{Ingredient, ItemStack, Made, Weaving};
use crate::wire::{Nbt, NbtCompound};

use super::stack::{components, entries, list, with};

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

    fn weave(&self, grid: &[Option<&ItemStack>], chosen: Option<u16>) -> Option<Made> {
        let [Some(banner), Some(dye), item] = *grid else {
            return None;
        };
        let pattern = match self.patterns(item) {
            [only] => only,
            all => all.get(usize::from(chosen?))?,
        };
        let colour = DYES.get(usize::from(dye.kind.dye?))?;
        let mut kept = components(banner);
        let mut layers = entries(&kept, PATTERNS).to_vec();
        if layers.len() >= LAYERS {
            return None;
        }
        let layer = NbtCompound::new()
            .with("color", Nbt::String((*colour).to_owned()))
            .with("pattern", Nbt::String(pattern.to_string()));
        layers.push(Nbt::Compound(layer));
        kept.insert(PATTERNS, list(layers));
        let stack = with(&banner.kind, 1, banner.damage, &kept)?;
        // The pattern item stays.
        Some(Made {
            stack,
            keep: vec![2],
        })
    }
}
