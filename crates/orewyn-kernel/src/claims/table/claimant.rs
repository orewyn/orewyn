//! A plugin that claims, as the tables were made from it.

use std::collections::{BTreeMap, BTreeSet};

use orewyn_contracts::{BlockHook, ItemClaim, PluginId};

use crate::kernel::slot::PluginSlot;

/// A plugin that claims blocks or items, as the tables were made from it.
#[derive(Debug)]
pub(super) struct Claimant {
    pub(super) id: PluginId,
    pub(super) blocks: BTreeMap<String, BTreeSet<BlockHook>>,
    pub(super) items: BTreeMap<String, ItemClaim>,
    pub(super) crafting: BTreeSet<String>,
    pub(super) weather: bool,
    pub(super) minecarts: bool,
}

impl Claimant {
    pub(super) fn new(slot: &PluginSlot) -> Self {
        Self {
            id: slot.manifest.id.clone(),
            blocks: slot.manifest.blocks.clone(),
            items: slot.manifest.items.clone(),
            crafting: slot.manifest.crafting.clone(),
            weather: slot.manifest.weather_ticks,
            minecarts: slot.manifest.minecarts,
        }
    }

    pub(super) fn is(&self, slot: &PluginSlot) -> bool {
        self.id == slot.manifest.id
            && self.blocks == slot.manifest.blocks
            && self.items == slot.manifest.items
            && self.crafting == slot.manifest.crafting
            && self.weather == slot.manifest.weather_ticks
            && self.minecarts == slot.manifest.minecarts
    }
}
