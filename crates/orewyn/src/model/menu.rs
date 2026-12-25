//! A menu that a plugin shows a player: a chest screen with named items
//! ([ADR 0128](../../../docs/adr/0128-plugin-menus.md)). A menu is not an
//! inventory: a click never moves an item.

use crate::model::item::ItemStack;
use crate::model::text::Text;

/// The most rows of 9 slots that a menu has.
pub const MENU_ROWS: u8 = 6;

/// A menu as one player sees it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Menu {
    /// Which menu of which plugin it is.
    pub id: MenuId,
    /// Rows of 9 slots, 1 to [`MENU_ROWS`].
    pub rows: u8,
    /// The title.
    pub title: Text,
    /// The items, at most one in a slot.
    pub items: Vec<MenuItem>,
    /// The vanilla screen in place of a chest of `rows`, which is then 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen: Option<MenuScreen>,
}

impl Menu {
    /// The slots above the player's own.
    #[must_use]
    pub fn slots(&self) -> u8 {
        self.screen.map_or(self.rows * 9, MenuScreen::slots)
    }
}

/// Declares the screens with their names in the menu registry and their slots.
macro_rules! screens {
    ($($variant:ident = $name:literal, $slots:literal;)*) => {
        /// A vanilla screen that shows a menu.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
        pub enum MenuScreen {
            $(#[doc = concat!("`", $name, "`")] $variant,)*
        }

        impl MenuScreen {
            /// The name in the menu registry, without its namespace.
            #[must_use]
            pub const fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => $name,)*
                }
            }

            /// The slots that the screen shows above the player's own.
            #[must_use]
            pub const fn slots(self) -> u8 {
                match self {
                    $(Self::$variant => $slots,)*
                }
            }

            /// The screen of a registry name.
            #[must_use]
            pub fn of(name: &str) -> Option<Self> {
                match name {
                    $($name => Some(Self::$variant),)*
                    _ => None,
                }
            }
        }
    };
}

screens! {
    Grid = "generic_3x3", 9;
    Hopper = "hopper", 5;
    ShulkerBox = "shulker_box", 27;
    Anvil = "anvil", 3;
    Furnace = "furnace", 3;
    BlastFurnace = "blast_furnace", 3;
    Smoker = "smoker", 3;
    BrewingStand = "brewing_stand", 5;
    Crafting = "crafting", 10;
    Enchantment = "enchantment", 2;
    Grindstone = "grindstone", 3;
    Smithing = "smithing", 4;
    Stonecutter = "stonecutter", 2;
    Loom = "loom", 4;
    CartographyTable = "cartography_table", 3;
    Beacon = "beacon", 1;
}

/// The longest name that an anvil takes, as in vanilla.
pub const MENU_TEXT: usize = 50;

/// What a player typed in the text field of a menu on an anvil screen.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MenuText {
    /// Which menu.
    pub menu: MenuId,
    /// The whole text of the field.
    pub text: String,
}

/// A working station that opens with no block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Station {
    /// A 3 by 3 crafting table.
    Crafting,
    /// A stonecutter.
    Stonecutter,
    /// A cartography table.
    Cartography,
    /// A smithing table.
    Smithing,
    /// The player's own ender chest.
    EnderChest,
}

impl Station {
    /// The station of a name in the menu registry, or `ender_chest`.
    #[must_use]
    pub fn of(name: &str) -> Option<Self> {
        Some(match name {
            "crafting" => Self::Crafting,
            "stonecutter" => Self::Stonecutter,
            "cartography_table" => Self::Cartography,
            "smithing" => Self::Smithing,
            "ender_chest" => Self::EnderChest,
            _ => return None,
        })
    }
}

/// The identity of a menu: each plugin numbers its own menus.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MenuId {
    /// The plugin ID.
    pub plugin: String,
    /// The plugin's number for the menu.
    pub number: u32,
}

/// One item of a menu.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MenuItem {
    /// The slot, 0 at the top left.
    pub slot: u8,
    /// What it shows; its count may pass the item's limit, up to 99.
    pub stack: ItemStack,
}

/// A click on a slot of a menu.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct MenuClick {
    /// Which menu.
    pub menu: MenuId,
    /// The slot, 0 at the top left.
    pub slot: u8,
    /// The mouse button: 0 left, 1 right.
    pub button: u8,
    /// Whether the player held shift.
    pub shift: bool,
}
