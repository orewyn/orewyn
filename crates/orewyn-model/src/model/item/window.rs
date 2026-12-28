//! What a client sees of an inventory screen, and its clicks on it.

use std::borrow::Cow;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::{BrewingTimes, Cut, FurnaceTimes, Ingredient, ItemStack};
use crate::model::text::Text;

/// How a client clicked, as the client numbers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ClickMode {
    /// A left or right click.
    Pickup,
    /// With shift held.
    QuickMove,
    /// A number key, or the off hand key, over a slot.
    Swap,
    /// The middle button, in creative mode.
    Clone,
    /// The drop key over a slot.
    Throw,
    /// One step of a drag.
    QuickCraft,
    /// A double click.
    PickupAll,
}

/// A click on a slot of a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct SlotClick {
    /// The window, 0 for the player's own inventory.
    pub window: i32,
    /// The slot of the window; -999 is outside of it.
    pub slot: i16,
    /// The button, or what the mode makes of it.
    pub button: i8,
    /// How.
    pub mode: ClickMode,
    /// The block of the open container, which the instance adds; `None` for the player's own
    /// inventory.
    pub block: Option<[i32; 3]>,
}

/// The timers of a screen, which change while its slots seldom do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Timers {
    /// A furnace.
    Furnace(FurnaceTimes),
    /// A brewing stand.
    Brewing(BrewingTimes),
}

/// A window as the client must show it now.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Window {
    /// 0 for the player's own inventory.
    pub id: i32,
    /// The name in the menu registry, without `minecraft:`; `None` for the player's
    /// inventory.
    pub menu: Option<Cow<'static, str>>,
    /// The title of the screen.
    pub title: Text,
    /// Every slot, the player's own 36 last (and, for window 0, the off hand after them).
    pub slots: Vec<Option<ItemStack>>,
    /// The stack on the cursor.
    pub cursor: Option<ItemStack>,
    /// The timers of a furnace or a brewing stand.
    pub timers: Option<Timers>,
    /// The list and the choice of a stonecutter.
    pub stonecutter: Option<Stonecutter>,
    /// The switches of a crafter.
    pub crafter: Option<CrafterScreen>,
    /// The buttons of an enchanting table.
    pub enchanting: Option<EnchantingScreen>,
    /// The levels and powers of a beacon.
    pub beacon: Option<crate::model::item::BeaconData>,
    /// The items that the three places of a smithing table take, which the client needs to
    /// let a player put them there.
    pub smithing: Option<[Ingredient; 3]>,
    /// The list of a villager's screen.
    pub merchant: Option<MerchantScreen>,
    /// The page of the book on a lectern.
    pub page: Option<i16>,
    /// The pattern that a loom marks, -1 for none.
    pub loom: Option<i16>,
    /// The levels that the result of an anvil costs.
    pub repair_cost: Option<u32>,
    /// The plugin menu that the window shows, so that the edge knows that it replaces the
    /// same menu and not another one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin_menu: Option<crate::model::menu::MenuId>,
    /// The mount whose screen it is, which its own packet opens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mount: Option<MountWindow>,
}

/// What the screen of a mount shows beside its slots.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MountWindow {
    /// The mount, by entity ID of the instance.
    pub entity: u64,
    /// The columns of 3 slots of its chest.
    pub columns: u8,
}

/// What a villager's screen shows beside its slots.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MerchantScreen {
    /// Its offers, in list order.
    pub offers: Vec<super::Offer>,
    /// The level of the villager, 1 to 5.
    pub level: u32,
    /// Its experience.
    pub xp: i32,
}

/// What a crafter screen shows beside its slots.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CrafterScreen {
    /// The disabled slots, one bit for each.
    pub disabled: u16,
    /// Whether it has a signal.
    pub powered: bool,
    /// What the nine slots make, which the screen shows beside them.
    pub result: Option<ItemStack>,
}

/// What an enchanting table screen shows beside its slots.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EnchantingScreen {
    /// The seed of the offers, from which the client draws its runes.
    pub seed: i32,
    /// Each button: the level it needs, 0 for none, and the enchantment it names, as
    /// its registry number with its level.
    pub offers: [(i32, Option<(i32, i32)>); 3],
}

/// What a stonecutter screen shows beside its slots.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Stonecutter {
    /// Every recipe, which the client filters by its input.
    pub recipes: Arc<[Cut]>,
    /// The chosen recipe, numbered among those of the input.
    pub selected: Option<u16>,
}
