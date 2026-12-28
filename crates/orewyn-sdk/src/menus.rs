//! Menus: a chest or other vanilla screen with named items that a player cannot
//! take. Menus can also have slots that a player can fill ([`Menu::open_slot`]). They can be
//! working stations with no block (`host:menus/write`). Each call applies after this tick's calls.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn shop(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
//!     let bread = MenuItem::new("bread").name(text!("Bread").color("gold"));
//!     let menu = Menu::new(3, text!("Shop")).item(13, bread.count(8));
//!     ctx.open_menu(player, 1, &menu)
//! }
//! # let _ = shop;
//! ```

use alloc::vec::Vec;

use crate::text::Text;

/// What one slot of a menu shows: any [`Item`](crate::items::Item).
pub type MenuItem = crate::items::Item;

/// A vanilla screen that shows a menu, with its slots numbered as vanilla does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Screen {
    /// The 3 by 3 of a dispenser: 9 slots.
    Grid,
    /// 5 slots in a row.
    Hopper,
    /// 27 slots.
    ShulkerBox,
    /// Two inputs, the result and a text field: 3 slots. What the player types
    /// raises [`PlayerMenuText`](crate::events::PlayerMenuText).
    Anvil,
    /// Input, fuel and result: 3 slots.
    Furnace,
    /// As a furnace.
    BlastFurnace,
    /// As a furnace.
    Smoker,
    /// 3 bottles, the ingredient and the fuel: 5 slots.
    BrewingStand,
    /// The result and the 3 by 3 grid: 10 slots.
    Crafting,
    /// The item and the lapis: 2 slots.
    Enchantment,
    /// 2 inputs and the result: 3 slots.
    Grindstone,
    /// 3 inputs and the result: 4 slots.
    Smithing,
    /// The input and the result: 2 slots.
    Stonecutter,
    /// 3 inputs and the result: 4 slots.
    Loom,
    /// 2 inputs and the result: 3 slots.
    CartographyTable,
    /// The payment: 1 slot.
    Beacon,
}

/// A working station that [`Ctx::open_station`](crate::Ctx::open_station) opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Station {
    /// A 3 by 3 crafting table.
    Crafting,
    /// A stonecutter.
    Stonecutter,
    /// A cartography table.
    CartographyTable,
    /// A smithing table.
    Smithing,
    /// The player's own ender chest.
    EnderChest,
}

#[cfg(orewyn_worlds)]
impl Screen {
    const fn name(self) -> &'static str {
        match self {
            Self::Grid => "generic_3x3",
            Self::Hopper => "hopper",
            Self::ShulkerBox => "shulker_box",
            Self::Anvil => "anvil",
            Self::Furnace => "furnace",
            Self::BlastFurnace => "blast_furnace",
            Self::Smoker => "smoker",
            Self::BrewingStand => "brewing_stand",
            Self::Crafting => "crafting",
            Self::Enchantment => "enchantment",
            Self::Grindstone => "grindstone",
            Self::Smithing => "smithing",
            Self::Stonecutter => "stonecutter",
            Self::Loom => "loom",
            Self::CartographyTable => "cartography_table",
            Self::Beacon => "beacon",
        }
    }
}

#[cfg(orewyn_worlds)]
impl Station {
    const fn name(self) -> &'static str {
        match self {
            Self::Crafting => "crafting",
            Self::Stonecutter => "stonecutter",
            Self::CartographyTable => "cartography_table",
            Self::Smithing => "smithing",
            Self::EnderChest => "ender_chest",
        }
    }
}

/// A menu of 1 to 6 rows of 9 slots, or on another vanilla screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Menu {
    rows: u8,
    title: Text,
    items: Vec<(u8, MenuItem)>,
    screen: Option<Screen>,
    open: Vec<u8>,
}

impl Menu {
    /// An empty menu.
    #[must_use]
    pub const fn new(rows: u8, title: Text) -> Self {
        Self {
            rows,
            title,
            items: Vec::new(),
            screen: None,
            open: Vec::new(),
        }
    }

    /// An empty menu on a vanilla screen other than a chest.
    #[must_use]
    pub const fn on(screen: Screen, title: Text) -> Self {
        Self {
            rows: 0,
            title,
            items: Vec::new(),
            screen: Some(screen),
            open: Vec::new(),
        }
    }

    /// Puts an item in a slot, 0 at the top left, in place of what was there.
    #[must_use]
    pub fn item(mut self, slot: u8, item: MenuItem) -> Self {
        self.items.retain(|(s, _)| *s != slot);
        self.items.push((slot, item));
        self
    }

    /// Lets the player fill and empty a slot, which then holds no item of the
    /// menu. [`Ctx::menu_items`](crate::Ctx::menu_items) reads what is in it,
    /// and it goes back to the player when the menu closes. An anvil has no
    /// open slots.
    ///
    /// ```
    /// use orewyn::prelude::*;
    ///
    /// let menu = Menu::new(1, text!("Recycler")).open_slot(3).open_slot(4);
    /// # let _ = menu;
    /// ```
    #[must_use]
    pub fn open_slot(mut self, slot: u8) -> Self {
        self.open.push(slot);
        self
    }
}

#[cfg(orewyn_worlds)]
mod calls;
mod trades;

pub use trades::{Trade, TradeMenu};
