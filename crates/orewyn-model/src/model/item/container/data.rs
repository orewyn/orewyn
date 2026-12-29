//! What a container block entity holds, as the kernel sees it.

use std::collections::BTreeMap;

use super::{BrewingTimes, CookingSlot, FurnaceTimes};
use crate::model::item::{CAMPFIRE_SLOTS, ItemStack};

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
